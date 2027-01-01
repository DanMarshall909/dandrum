//! Runs git in a studio's folder in a way that is the same on every computer: no settings,
//! hooks, signing or ignore rules but the studio's own.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{char, env, path, thread};

use crate::process::outlive_others;

/// Who records, so that git need not know the person.
pub const NAME: &str = "Dandrum";
pub const EMAIL: &str = "studio@dandrum.invalid";

const NOTHING: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
const SETTINGS: [&str; 8] = [
    "core.autocrlf=false",
    "core.safecrlf=false",
    "core.fsmonitor=false",
    "core.quotePath=false",
    "commit.gpgSign=false",
    "tag.gpgSign=false",
    "gc.auto=0",
    // What is forgotten would stay in a log of where each name once led.
    "core.logAllRefUpdates=false",
];
const EMPTY_SETTINGS: [&str; 3] = ["core.hooksPath", "core.excludesFile", "core.attributesFile"];

/// Why the system did not do something, in its own words.
pub fn reason(error: io::Error) -> String {
    error.to_string()
}

/// A file's name may hold bytes that are no text, as in old sample packs. Each such byte is one of
/// 256 letters that Unicode leaves to programs, so that what git is given is what it printed.
const ODD_BYTES: u32 = 0x10_FF00;

fn odd_byte(letter: char) -> Option<u8> {
    let above = u32::from(letter).checked_sub(ODD_BYTES)?;
    u8::try_from(above).ok()
}

pub(crate) fn text_of(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let odd = |byte: &u8| char::from_u32(ODD_BYTES + u32::from(*byte));
    for chunk in bytes.utf8_chunks() {
        for letter in chunk.valid().chars() {
            match odd_byte(letter) {
                Some(_) => text.extend(letter.to_string().as_bytes().iter().filter_map(odd)),
                None => text.push(letter),
            }
        }
        text.extend(chunk.invalid().iter().filter_map(odd));
    }
    text
}

pub(crate) fn bytes_of(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len());
    for letter in text.chars() {
        match odd_byte(letter) {
            Some(byte) => bytes.push(byte),
            None => bytes.extend(letter.encode_utf8(&mut [0; 4]).as_bytes()),
        }
    }
    bytes
}

#[cfg(unix)]
pub(crate) fn name_of(text: &str) -> OsString {
    std::os::unix::ffi::OsStringExt::from_vec(bytes_of(text))
}

#[cfg(not(unix))] // where every name is text
pub(crate) fn name_of(text: &str) -> OsString {
    text.into()
}

/// Which files git is to work on.
#[derive(Clone, Copy)]
enum Index {
    Timeline,
    /// A list that is made for one task.
    Apart,
    /// The musician's own staging area, which is only read.
    Own,
}

impl Index {
    fn file(self) -> &'static str {
        match self {
            Index::Timeline => "studio-index",
            Index::Apart => "studio-index-apart",
            Index::Own => "index",
        }
    }
}

pub struct Git {
    program: String,
    folder: PathBuf,
    dir: PathBuf,
    /// The same, but where several folders share one repository, which git calls worktrees.
    shared: PathBuf,
}

impl Git {
    /// The repository that a studio is, or why it is none.
    pub fn open(folder: &Path) -> Result<Self, String> {
        Self::open_with("git", folder)
    }

    pub(crate) fn open_with(program: &str, folder: &Path) -> Result<Self, String> {
        if !folder.is_dir() {
            return Err(format!("There is no folder {}.", folder.display()));
        }
        // git runs in the folder, so that a path from anywhere else would lead it astray.
        let folder = path::absolute(folder).map_err(reason)?;
        let mut git = Self {
            program: program.to_owned(),
            dir: folder.join(".git"),
            folder,
            shared: PathBuf::new(),
        };
        git.run(&["version"])?;
        if !git.dir.exists() {
            return Err(
                "The studio is not a git repository of its own, so its versions are not kept. \
                 Run `git init` in its folder to keep them."
                    .into(),
            );
        }
        git.dir = name_of(&git.run(&["rev-parse", "--absolute-git-dir"])?).into();
        git.shared = git.path_of(&git.run(&["rev-parse", "--git-common-dir"])?);
        Ok(git)
    }

    /// Where a file is that git names.
    pub fn path_of(&self, file: &str) -> PathBuf {
        self.folder.join(name_of(file))
    }

    /// A file of git's, or of ours beside them.
    pub fn shared_file(&self, name: &str) -> PathBuf {
        self.shared.join(name)
    }

    /// Keeps every other program that records this studio waiting until it is dropped.
    pub fn lock(&self) -> Result<File, String> {
        let file = File::create(self.shared_file("studio-lock")).map_err(reason)?;
        file.lock().map_err(reason)?;
        Ok(file)
    }

    /// What `git <words>` prints, without the end of its last line.
    pub fn run(&self, words: &[&str]) -> Result<String, String> {
        self.feed(words, "")
    }

    /// The same, of a command that reads `input`.
    pub fn feed(&self, words: &[&str], input: &str) -> Result<String, String> {
        self.start(words, input, Index::Timeline)
    }

    /// The same, with a list of files that is not the timeline's own.
    pub fn feed_apart(&self, words: &[&str], input: &str) -> Result<String, String> {
        self.start(words, input, Index::Apart)
    }

    /// What a command prints that reads the musician's own staging area.
    pub fn run_on_own(&self, words: &[&str]) -> Result<String, String> {
        self.start(words, "", Index::Own)
    }

    /// Starts a command that goes on when this program has ended.
    pub fn leave(&self, words: &[&str]) {
        let mut command = self.command(words, Index::Timeline);
        let none = || Stdio::null();
        let _ = command.stdin(none()).stdout(none()).stderr(none()).spawn();
    }

    fn command(&self, words: &[&str], index: Index) -> Command {
        let mut command = Command::new(&self.program);
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        for setting in SETTINGS {
            command.args(["-c", setting]);
        }
        for setting in EMPTY_SETTINGS {
            command.args(["-c", &format!("{setting}={NOTHING}")]);
        }
        command
            .args(words.iter().map(|word| name_of(word)))
            .current_dir(&self.folder)
            .envs([
                ("GIT_CONFIG_NOSYSTEM", "1"),
                ("GIT_CONFIG_GLOBAL", NOTHING),
                ("GIT_TERMINAL_PROMPT", "0"),
                ("LC_ALL", "C"),
                ("GIT_AUTHOR_NAME", NAME),
                ("GIT_AUTHOR_EMAIL", EMAIL),
                ("GIT_COMMITTER_NAME", NAME),
                ("GIT_COMMITTER_EMAIL", EMAIL),
            ])
            .env("GIT_DIR", &self.dir)
            .env("GIT_WORK_TREE", &self.folder)
            .env("GIT_INDEX_FILE", self.dir.join(index.file()));
        command
    }

    fn start(&self, words: &[&str], input: &str, index: Index) -> Result<String, String> {
        outlive_others();
        let mut child = self
            .command(words, index)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| match error.kind() {
                ErrorKind::NotFound => "Keeping versions needs git, which is not installed.".into(),
                _ => format!("git cannot be started: {error}."),
            })?;
        let mut pipe = child.stdin.take().expect("its input was asked for");
        let done = thread::scope(|scope| {
            // On another thread, as git may print before it has read everything.
            scope.spawn(move || pipe.write_all(&bytes_of(input)));
            child.wait_with_output()
        })
        .map_err(reason)?;
        if !done.status.success() {
            let said = String::from_utf8_lossy(&done.stderr);
            return Err(format!(
                "git {} failed: {}",
                words.first().unwrap_or(&""),
                said.trim()
            ));
        }
        let printed = text_of(&done.stdout);
        Ok(printed.strip_suffix('\n').unwrap_or(&printed).to_owned())
    }

    /// The object that a name stands for, or nothing.
    pub fn find(&self, name: &str) -> Option<String> {
        let words = ["rev-parse", "--verify", "--quiet", "--end-of-options", name];
        self.run(&words).ok()
    }

    /// What git keeps for each folder that shares the repository, but for the one that it was made in.
    fn worktrees(&self) -> Vec<PathBuf> {
        let listed = fs::read_dir(self.shared_file("worktrees"));
        let listed = listed.into_iter().flatten().flatten();
        listed.map(|one| one.path()).collect()
    }

    /// The other folders that share the repository and are there.
    pub fn others(&self) -> Vec<Self> {
        // Each has a file that names the `.git` in its folder.
        let named = self.worktrees().into_iter().filter_map(|one| {
            let named = fs::read(one.join("gitdir")).ok()?;
            Some(PathBuf::from(name_of(text_of(&named).trim_end())))
        });
        let places: Vec<_> = named.chain([self.shared.clone()]).collect();
        let folders = places.iter().filter_map(|place| place.parent());
        let opened = folders.filter_map(|folder| Self::open_with(&self.program, folder).ok());
        opened
            .filter(|other| other.dir != self.dir && other.shares(self))
            .collect()
    }

    fn shares(&self, other: &Self) -> bool {
        let of = |git: &Self| fs::canonicalize(&git.shared).ok();
        of(self) == of(other)
    }

    /// Lets the next snapshot of every folder that shares the repository read all files anew, also of
    /// one that is not there now.
    pub fn clear_timelines(&self) -> Result<(), String> {
        for dir in self.worktrees().into_iter().chain([self.shared.clone()]) {
            match fs::remove_file(dir.join(Index::Timeline.file())) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(reason(error)),
                _ => {}
            }
        }
        Ok(())
    }

    /// Forgets the list of files that `feed_apart` works on.
    pub fn clear_apart(&self) {
        let _ = fs::remove_file(self.dir.join(Index::Apart.file()));
    }
}

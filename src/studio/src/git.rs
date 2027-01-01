//! Runs git in a studio's folder in a way that is the same on every computer: no settings,
//! hooks, signing or ignore rules but the studio's own.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, thread};

/// Who records, so that git need not know the person.
pub const NAME: &str = "Dandrum";
pub const EMAIL: &str = "studio@dandrum.invalid";

const NOTHING: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
const SETTINGS: [&str; 7] = [
    "core.autocrlf=false",
    "core.safecrlf=false",
    "core.fsmonitor=false",
    "core.quotePath=false",
    "commit.gpgSign=false",
    "tag.gpgSign=false",
    "gc.auto=0",
];
const EMPTY_SETTINGS: [&str; 3] = ["core.hooksPath", "core.excludesFile", "core.attributesFile"];

/// Why the system did not do something, in its own words.
pub fn reason(error: io::Error) -> String {
    error.to_string()
}

pub struct Git {
    program: String,
    folder: PathBuf,
    dir: PathBuf,
}

impl Git {
    /// The repository that a studio is, or why it is none.
    pub fn open(folder: &Path) -> Result<Self, String> {
        Self::open_with("git", folder)
    }

    pub(crate) fn open_with(program: &str, folder: &Path) -> Result<Self, String> {
        let mut git = Self {
            program: program.to_owned(),
            folder: folder.to_owned(),
            dir: folder.join(".git"),
        };
        if !folder.is_dir() {
            return Err(format!("There is no folder {}.", folder.display()));
        }
        git.run(&["version"])?;
        if !git.dir.exists() {
            return Err(
                "The studio is not a git repository of its own, so its versions are not kept. \
                 Run `git init` in its folder to keep them."
                    .into(),
            );
        }
        git.dir = git.run(&["rev-parse", "--absolute-git-dir"])?.into();
        Ok(git)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// A file of ours beside git's own.
    pub fn own_file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Keeps every other program that records this studio waiting until it is dropped.
    pub fn lock(&self) -> Result<File, String> {
        let file = File::create(self.own_file("studio-lock")).map_err(reason)?;
        file.lock().map_err(reason)?;
        Ok(file)
    }

    /// What `git <words>` prints, without the end of its last line.
    pub fn run(&self, words: &[&str]) -> Result<String, String> {
        self.feed(words, "")
    }

    /// The same, of a command that reads `input`.
    pub fn feed(&self, words: &[&str], input: &str) -> Result<String, String> {
        self.start(words, input, "studio-index")
    }

    /// The same, with a list of files that is not the timeline's own.
    pub fn feed_apart(&self, words: &[&str], input: &str) -> Result<String, String> {
        self.start(words, input, "studio-index-apart")
    }

    /// Starts a command that goes on when this program has ended.
    pub fn leave(&self, words: &[&str]) {
        let mut command = self.command(words, "studio-index");
        let none = || Stdio::null();
        let _ = command.stdin(none()).stdout(none()).stderr(none()).spawn();
    }

    fn command(&self, words: &[&str], index: &str) -> Command {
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
            .args(words)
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
            .env("GIT_INDEX_FILE", self.own_file(index));
        command
    }

    fn start(&self, words: &[&str], input: &str, index: &str) -> Result<String, String> {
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
            scope.spawn(move || pipe.write_all(input.as_bytes()));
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
        let printed = String::from_utf8_lossy(&done.stdout);
        Ok(printed.strip_suffix('\n').unwrap_or(&printed).to_owned())
    }

    /// The object that a name stands for, or nothing.
    pub fn find(&self, name: &str) -> Option<String> {
        let words = ["rev-parse", "--verify", "--quiet", "--end-of-options", name];
        self.run(&words).ok()
    }

    /// Forgets the list of files that `feed_apart` works on.
    pub fn clear_apart(&self) {
        let _ = fs::remove_file(self.own_file("studio-index-apart"));
    }
}

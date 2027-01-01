//! What a studio was, kept with git in its own folder: a timeline of snapshots that is only
//! ever added to, and versions, which are tags on it. The studio's branch, its staging area
//! and its remotes are never touched.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use serde::Serialize;

use crate::git::{EMAIL, Git, bytes_of, reason, text_of};

/// Where the timeline is. Others could lie beside it.
pub const TIMELINE: &str = "refs/studio/timeline/main";
/// Names the snapshot whose files one brought back.
const RESTORED_FROM: &str = "Restored-From";
const SONGS: &str = "songs";
/// Which song is open, which is part of no song and not of the instrument.
const OPEN_SONG: &str = "data/open-song.txt";
/// Where what is added to versions is, which git calls notes.
const NOTES: &str = "--ref=refs/notes/studio";
const CLOCK: &str = "format-local:%Y-%m-%d %H:%M:%S";
/// From how many loose files on git's store is tidied.
const TIDY_FROM: usize = 2000;
/// The most files that a reason names.
pub const NAMED_FILES: usize = 3;
/// Beside git's own files while something is forgotten: every object that was recorded before, and after
/// `FORGOTTEN` those that are what the forgotten file held. It is there after an interruption.
const UNFINISHED: &str = "studio-forget";
const FORGOTTEN: char = '!';
/// Beside them for good: what was forgotten, so that just that is never recorded again, whatever becomes of
/// the rules in `.gitignore`. For each file the path that was given, the object that it was and its own path.
const KEPT_OUT: &str = "studio-forgotten";
/// How many files git is given at once, as the words of one command may not be too long.
const HASHED_AT_ONCE: usize = 200;
const IGNORE: &str = ".gitignore";
/// Has git follow the studio's own rules and none of the computer's.
const RULES: &str = "--exclude-per-directory=.gitignore";
/// The most words of a version's message in its name.
const NAME_WORDS: usize = 5;

/// The state of every file at a time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    pub id: String,
    /// On this computer's clock, as `2027-01-31 18:05:09`.
    pub time: String,
    pub reason: String,
    /// The snapshot or version whose files this one brought back.
    pub from: Option<String>,
}

/// A snapshot with a name and a message.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Version {
    pub name: String,
    pub snapshot: String,
    pub time: String,
    pub message: String,
    /// What was added to it later, or nothing.
    pub note: String,
    /// The tag itself, which its name and its snapshot are not.
    pub id: String,
}

/// What opening a studio found.
#[derive(Debug, PartialEq)]
pub struct Opened {
    pub recorded: Option<Snapshot>,
    /// The newest version, if the files are those of an older one, as in a fresh copy.
    pub newer: Option<Version>,
}

/// What is not in the last version, or not so.
#[derive(Debug, PartialEq)]
pub struct Changes {
    /// Nothing if there is no version. The changes are then those since the first snapshot.
    pub since: Option<Version>,
    pub files: Vec<String>,
    /// As git writes them.
    pub differences: String,
    /// Newest first.
    pub snapshots: Vec<Snapshot>,
}

/// What was taken out of all that is recorded.
#[derive(Debug, Default, PartialEq)]
pub struct Forgotten {
    pub snapshots: usize,
    pub versions: usize,
    /// Whether git still has it, as something that Dandrum does not change holds it.
    pub is_held: bool,
    /// Whether the file is still in the folder, and no rule in `.gitignore` leaves it out.
    pub is_let_in: bool,
}

/// What of an earlier state is brought back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    Everything,
    /// All but the songs.
    Instrument,
    /// A file, or a folder such as a song's.
    Path(&'a str),
}

/// A file that was forgotten.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct KeptOut {
    path: String,
    id: String,
    file: String,
}

pub struct History {
    git: Git,
}

impl History {
    pub fn open(folder: &Path) -> Result<Self, String> {
        Git::open(folder).map(|git| Self { git })
    }

    #[cfg(test)]
    pub(crate) fn of(git: Git) -> Self {
        Self { git }
    }

    /// Adds the files as they are to the timeline, with the names of those that changed.
    /// Nothing if they are as they were.
    pub fn record(&self) -> Result<Option<Snapshot>, String> {
        let _lock = self.git.lock()?;
        self.record_locked("", None)
    }

    /// An empty reason is the names of the files.
    fn record_locked(&self, reason: &str, from: Option<&str>) -> Result<Option<Snapshot>, String> {
        let tree = self.read_files()?;
        let head = self.git.find(TIMELINE);
        if let Some(head) = &head
            && self.tree_of(head)? == tree
        {
            return Ok(None);
        }
        let parent = match &head {
            Some(head) => Some(head.clone()),
            None => self.begins_at(&tree)?,
        };
        let mut message = match &parent {
            Some(parent) if reason.is_empty() => {
                let files = self.changed(&self.tree_of(parent)?, &tree)?;
                let named = files.iter().take(NAMED_FILES).cloned().collect::<Vec<_>>();
                match files.len().saturating_sub(NAMED_FILES) {
                    0 => format!("Changed {}", named.join(", ")),
                    more => format!("Changed {} and {more} more", named.join(", ")),
                }
            }
            _ => reason.to_owned(),
        };
        if let Some(from) = from {
            message += &format!("\n\n{RESTORED_FROM}: {from}");
        }
        let mut words = vec!["commit-tree", &tree, "-m", &message];
        if let Some(parent) = &parent {
            words.extend(["-p", parent]);
        }
        let id = self.git.run(&words)?;
        // Refused if something else has moved it since.
        let before = head.unwrap_or_else(|| "0".repeat(id.len()));
        self.git.run(&["update-ref", TIMELINE, &id, &before])?;
        Ok(self.list(&["--max-count=1", &id])?.pop())
    }

    /// What the first snapshot follows: the version that the files are, or else the branch.
    fn begins_at(&self, tree: &str) -> Result<Option<String>, String> {
        let version = self.version_of(tree)?.map(|version| version.snapshot);
        Ok(version.or_else(|| self.git.find("HEAD^{commit}")))
    }

    /// Reads every file but those that the studio's own rules leave out. Gives their tree.
    fn read_files(&self) -> Result<String, String> {
        let git = &self.git;
        let drop = ["update-index", "-z", "--force-remove", "--stdin"];
        // Left out from now on, though an earlier snapshot has them.
        let left_out = git.run(&["ls-files", "-z", "--cached", "--ignored", RULES])?;
        git.feed(&drop, &left_out)?;
        let found = git.run(&["ls-files", "-z", "--cached", "--others", RULES])?;
        let mut links: HashMap<&str, bool> = HashMap::new();
        let mut is_link = |folder| {
            *links.entry(folder).or_insert_with(|| {
                fs::symlink_metadata(git.path_of(folder)).is_ok_and(|found| found.is_symlink())
            })
        };
        let (mut files, mut dropped) = (Vec::new(), Vec::new());
        for file in found.split_terminator('\0') {
            let is = |path: &str| fs::symlink_metadata(git.path_of(path)).ok();
            // One that lies elsewhere since its folder is a link to there, which is all that git records.
            let is_elsewhere = folders_of(file).any(&mut is_link);
            // A file that is a folder now, or a repository within the studio, which is not its own.
            let is_folder = is(file.trim_end_matches('/')).is_some_and(|found| found.is_dir());
            match is_elsewhere || is_folder {
                true => dropped.push(file),
                false => files.push(file),
            }
        }
        let forgotten = self.forgotten_among(&files)?;
        files.retain(|file| !forgotten.contains(file));
        dropped.extend(forgotten);
        git.feed(&drop, &ended(&dropped))?;
        let add = [
            "update-index",
            "-z",
            "--add",
            "--remove",
            "--replace",
            "--stdin",
        ];
        git.feed(&add, &ended(&files))?;
        git.run(&["write-tree"])
    }

    /// The files that are there and that no snapshot holds only because each holds just what was forgotten
    /// of it. Once one changes it is recorded, as it may be a new one that began the same.
    pub fn left_out(&self) -> Result<Vec<String>, String> {
        let found = names(&self.git.run(&["ls-files", "-z", "--others", RULES])?);
        let found: Vec<_> = found.iter().map(String::as_str).collect();
        let mut left_out: Vec<_> = self.forgotten_among(&found)?.into_iter().collect();
        left_out.sort_unstable();
        Ok(left_out.into_iter().map(str::to_owned).collect())
    }

    fn kept_out(&self) -> Result<Vec<KeptOut>, String> {
        let place = self.git.shared_file(KEPT_OUT);
        let damaged = |why: &str| {
            format!(
                "The list of what was forgotten, {}, cannot be read: {why}. Nothing is recorded without it, as that could \
                 bring a forgotten file back. If you delete the list, forgotten files that are still in the studio can be \
                 recorded again.",
                place.display()
            )
        };
        let list = match fs::read(&place) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            read => text_of(&read.map_err(|error| damaged(&error.to_string()))?),
        };
        let fields: Vec<&str> = list.split_terminator('\0').collect();
        let (all, rest) = fields.as_chunks();
        if !rest.is_empty() || !list.ends_with('\0') {
            return Err(damaged("its end is missing"));
        }
        let read = |one: &[&str; 3]| {
            let [path, id, file] = one.map(str::to_owned);
            KeptOut { path, id, file }
        };
        Ok(all.iter().map(read).collect())
    }

    /// Those of some files that hold just what was forgotten of them. Git's store is not given what they hold.
    fn forgotten_among<'a>(&self, files: &[&'a str]) -> Result<HashSet<&'a str>, String> {
        let git = &self.git;
        let kept_out = self.kept_out()?;
        let mut known: HashMap<&str, HashSet<&str>> = HashMap::new();
        for one in &kept_out {
            known.entry(&one.file).or_default().insert(&one.id);
        }
        let mut forgotten = HashSet::new();
        let mut plain = Vec::new();
        for file in files.iter().filter(|file| known.contains_key(**file)) {
            let place = git.path_of(file);
            if let Ok(target) = fs::read_link(&place) {
                // Git records where it leads.
                let target = text_of(target.as_os_str().as_encoded_bytes());
                if known[file].contains(&*git.feed(&["hash-object", "--stdin"], &target)?) {
                    forgotten.insert(*file);
                }
            } else if place.is_file() {
                plain.push(*file);
            }
        }
        for some in plain.chunks(HASHED_AT_ONCE) {
            // Also as it was if the rules for the ends of its lines have changed since.
            for way in [
                &["hash-object", "--"][..],
                &["hash-object", "--no-filters", "--"],
                &["-c", "core.autocrlf=input", "hash-object", "--"],
            ] {
                let ids = git.run(&[way, some].concat())?;
                let same = some.iter().zip(ids.lines());
                forgotten.extend(
                    same.filter(|(file, id)| known[*file].contains(id))
                        .map(|(file, _)| *file),
                );
            }
        }
        Ok(forgotten)
    }

    /// The rules that `forget` has made and that are there, each with the folder whose `.gitignore` has it.
    fn rules_made(&self) -> Result<Vec<(String, String)>, String> {
        let paths: BTreeSet<_> = self.kept_out()?.into_iter().map(|one| one.path).collect();
        let mut made = Vec::new();
        for path in paths {
            let (folder, name) = in_folder(&path);
            for (folder, path) in BTreeSet::from([("", &*path), (folder, name)]) {
                let rules = fs::read(self.git.path_of(folder).join(IGNORE)).unwrap_or_default();
                if has_line(&rules, &rule_against(path)) {
                    made.push((folder.to_owned(), path.to_owned()));
                }
            }
        }
        Ok(made)
    }

    /// The folders that are repositories of their own, which no snapshot holds.
    pub fn repositories_within(&self) -> Result<Vec<String>, String> {
        let mut found = names(&self.git.run(&["ls-files", "-z", "--others", RULES])?);
        found.retain(|name| name.ends_with('/'));
        Ok(found)
    }

    /// The files that are not in both trees, or not the same.
    fn changed(&self, before: &str, after: &str) -> Result<Vec<String>, String> {
        let words = ["diff-tree", "-r", "-z", "--name-only", before, after];
        Ok(names(&self.git.run(&words)?))
    }

    fn tree_of(&self, commit: &str) -> Result<String, String> {
        self.git
            .run(&["rev-parse", "--verify", &format!("{commit}^{{tree}}")])
    }

    /// The timeline, newest first.
    pub fn snapshots(&self) -> Result<Vec<Snapshot>, String> {
        if self.git.find(TIMELINE).is_none() {
            return Ok(Vec::new());
        }
        self.list(&[TIMELINE])
    }

    fn list(&self, which: &[&str]) -> Result<Vec<Snapshot>, String> {
        let ours = format!("--committer={EMAIL}");
        let clock = format!("--date={CLOCK}");
        let format =
            format!("--format=%H%x00%cd%x00%s%x00%(trailers:key={RESTORED_FROM},valueonly)%x1e");
        let log = ["log", "--first-parent", &ours, &clock, &format];
        let words = [&log[..], which].concat();
        let read = |record: &str| {
            let mut fields = record.trim_start().split('\0');
            let mut next = || fields.next().unwrap_or_default().trim().to_owned();
            Snapshot {
                id: next(),
                time: next(),
                reason: next(),
                from: Some(next()).filter(|from| !from.is_empty()),
            }
        };
        Ok(records(&self.git.run(&words)?).map(read).collect())
    }

    /// Records what has changed and makes it a version. An empty message is a list of the
    /// files that changed since the last one.
    pub fn save(&self, message: &str) -> Result<Version, String> {
        let _lock = self.git.lock()?;
        let mut message = message.trim().to_owned();
        if message.is_empty() {
            let files = self.changes_locked()?.files;
            message = match files.len() {
                0 => "Saved with no changes".to_owned(),
                _ => format!("Changed {}", files.join(", ")),
            };
        }
        let message = &message;
        self.record_locked(&format!("Saved: {}", first_line(message)), None)?;
        let name = self.new_name(message)?;
        self.git.run(&[
            "tag",
            "--annotate",
            "--cleanup=whitespace", // and no line taken for a comment
            "--message",
            message,
            &name,
            TIMELINE,
        ])?;
        self.version(&name)
    }

    /// A date and some words, which two copies of a studio seldom have both.
    fn new_name(&self, message: &str) -> Result<String, String> {
        // git knows the time of day here: `name <email> seconds +hhmm`.
        let who = self.git.run(&["var", "GIT_COMMITTER_IDENT"])?;
        let mut from_end = who.rsplit(' ');
        let zone: i64 = from_end
            .next()
            .and_then(|zone| zone.parse().ok())
            .unwrap_or(0);
        let seconds: i64 = from_end
            .next()
            .and_then(|time| time.parse().ok())
            .unwrap_or(0);
        let words: Vec<String> = first_line(message)
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(NAME_WORDS)
            .map(str::to_ascii_lowercase)
            .collect();
        let words = if words.is_empty() {
            "save".to_owned()
        } else {
            words.join("-")
        };
        let day = date(seconds + (zone / 100 * 60 + zone % 100) * 60);
        let name = format!("{day}-{words}");
        let mut names =
            std::iter::once(name.clone()).chain((2..).map(|count| format!("{name}-{count}")));
        let free = names.find(|name| self.git.find(&format!("refs/tags/{name}")).is_none());
        Ok(free.expect("there is always another number"))
    }

    /// The versions, newest first. A tag that the musician made is none.
    pub fn versions(&self) -> Result<Vec<Version>, String> {
        let format = format!(
            "--format=%(refname:strip=2)%00%(taggeremail:trim)%00%(*objecttype)%00%(*objectname)%00%(objectname)%00%(taggerdate:unix)%00%(taggerdate:{CLOCK})%00%(contents)%1e"
        );
        let words = [
            "for-each-ref",
            "--sort=-version:refname",
            "--sort=-taggerdate",
            &format,
            "refs/tags",
        ];
        let read = |record: &str| {
            let mut fields = record.trim_start().splitn(8, '\0');
            let mut next = || fields.next().unwrap_or_default().trim().to_owned();
            let (name, maker, kind) = (next(), next(), next());
            let (snapshot, id, seconds) = (next(), next(), next());
            let version = Version {
                name,
                snapshot,
                id,
                time: next(),
                message: next(),
                note: String::new(),
            };
            (maker == EMAIL && kind == "commit").then_some((seconds, version))
        };
        let mut found: Vec<_> = records(&self.git.run(&words)?).filter_map(read).collect();
        // Of those made within one second, what led to which says which is newer.
        let ids = found.iter().map(|(_, version)| version.snapshot.as_str());
        let words: Vec<&str> = ["rev-list", "--topo-order"]
            .into_iter()
            .chain(ids)
            .collect();
        let led = match found.is_empty() {
            true => String::new(),
            false => self.git.run(&words)?,
        };
        let places: HashMap<_, _> = led.lines().zip(0_usize..).collect();
        let place = |version: &Version| places.get(version.snapshot.as_str()).copied();
        for one_second in found.chunk_by_mut(|one, next| one.0 == next.0) {
            one_second.sort_by_key(|(_, version)| place(version).unwrap_or(usize::MAX));
        }
        let mut versions: Vec<_> = found.into_iter().map(|(_, version)| version).collect();
        let notes = self.git.run(&["notes", NOTES, "list"])?;
        for version in &mut versions {
            if notes.lines().any(|line| line.ends_with(&version.id)) {
                version.note = self.git.run(&["notes", NOTES, "show", &version.id])?;
            }
        }
        Ok(versions)
    }

    fn version_of(&self, tree: &str) -> Result<Option<Version>, String> {
        for version in self.versions()? {
            if self.tree_of(&version.snapshot)? == tree {
                return Ok(Some(version));
            }
        }
        Ok(None)
    }

    /// Adds to what is known of a version, which stays as it is.
    pub fn note(&self, name: &str, text: &str) -> Result<(), String> {
        let _lock = self.git.lock()?;
        let version = self.version(name)?;
        let words = ["notes", NOTES, "append", "--message", text, &version.id];
        self.git.run(&words).map(|_| ())
    }

    fn version(&self, name: &str) -> Result<Version, String> {
        let mut versions = self.versions()?;
        let at = versions.iter().position(|version| version.name == name);
        at.map(|at| versions.swap_remove(at)).ok_or_else(|| {
            let names: Vec<_> = versions
                .iter()
                .map(|version| version.name.as_str())
                .collect();
            format!(
                "There is no version {name:?}. The versions are: {}.",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            )
        })
    }

    /// What is different from the last version, also in files that no snapshot holds yet.
    pub fn changes(&self) -> Result<Changes, String> {
        let _lock = self.git.lock()?;
        self.changes_locked()
    }

    fn changes_locked(&self) -> Result<Changes, String> {
        let now = self.read_files()?;
        let since = self.versions()?.into_iter().next();
        let mut snapshots = self.snapshots()?;
        let before = match &since {
            Some(version) => {
                let after = format!("{}..{TIMELINE}", version.snapshot);
                snapshots = match snapshots.is_empty() {
                    true => snapshots,
                    false => self.list(&[&after])?,
                };
                version.snapshot.clone()
            }
            None => match snapshots.pop() {
                Some(first) => first.id,
                None => now.clone(),
            },
        };
        let before = self.tree_of(&before)?;
        let differences = ["diff-tree", "-r", "-p", "--no-ext-diff", "--no-textconv"];
        Ok(Changes {
            since,
            files: self.changed(&before, &now)?,
            differences: self
                .git
                .run(&[&differences[..], &[&before, &now]].concat())?,
            snapshots,
        })
    }

    /// Records a studio that is opened.
    pub fn begin(&self) -> Result<Opened, String> {
        let _lock = self.git.lock()?;
        let recorded = self.record_locked("Opened", None)?;
        let tree = self.tree_of(TIMELINE)?;
        let is_older = self.version_of(&tree)?;
        let newest = self.versions()?.into_iter().next();
        let newer =
            newest.filter(|newest| is_older.is_some_and(|older| older.snapshot != newest.snapshot));
        Ok(Opened { recorded, newer })
    }

    /// Writes files as they were in a version or a snapshot into the folder, and records that.
    /// What was there is recorded before. Gives the files that changed.
    pub fn restore(&self, from: &str, part: Part) -> Result<Vec<String>, String> {
        let _lock = self.git.lock()?;
        let source = self
            .git
            .find(&format!("{from}^{{commit}}"))
            .ok_or_else(|| format!("There is no version or snapshot {from:?}."))?;
        self.record_locked(&format!("Before bringing back {from}"), None)?;
        let now = self.tree_of(TIMELINE)?;
        let wanted = self.tree_with(&now, &self.tree_of(&source)?, part, from)?;
        let changed = self.changed(&now, &wanted)?;
        self.refuse_to_lose(&now, &wanted)?;
        let rules = self.rules_made()?;
        self.git.run(&["read-tree", "-m", "-u", &now, &wanted])?;
        // An older `.gitignore` lacks what was forgotten since, which may have changed in the folder.
        for (folder, path) in rules {
            // Where it cannot be written, as the folder is gone, the files are brought back all the same.
            let _ = add_rule(&self.git, &folder, &path, false);
        }
        self.record_locked(&format!("Brought back {from}"), Some(&source))?;
        Ok(changed)
    }

    /// Refuses to write over a file that no snapshot holds, as the studio's rules leave it out.
    fn refuse_to_lose(&self, now: &str, wanted: &str) -> Result<(), String> {
        let held = self.git.run(&["ls-tree", "-r", "-z", "--name-only", now])?;
        let held: HashSet<&str> = held.split('\0').collect();
        let words = ["diff-tree", "-r", "-z", "--name-only", "--diff-filter=A"];
        let mut lost = BTreeSet::new();
        for file in names(&self.git.run(&[&words[..], &[now, wanted]].concat())?) {
            // What is in its place: a file where one of its folders goes, itself, or all in a folder.
            let is = |place: &str| fs::symlink_metadata(self.git.path_of(place)).ok();
            let is_file = |place: &&str| is(place).is_some_and(|found| !found.is_dir());
            // What is behind the first, should that be a link, is not in the way.
            let first = folders_of(&file).chain([file.as_str()]).find(is_file);
            if let Some(first) = first {
                lost.insert(first.to_owned());
            } else if is(&file).is_some_and(|found| found.is_dir()) {
                lost.extend(self.files_in(&file)?);
            }
        }
        lost.retain(|file| !held.contains(file.as_str()));
        if lost.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{} would be written over, and no snapshot holds it, as .gitignore leaves it out \
             or it is a git repository of its own. \
             Move it away first.",
            lost.into_iter().collect::<Vec<_>>().join(", ")
        ))
    }

    /// Every file in a folder, also what the rules leave out.
    fn files_in(&self, folder: &str) -> Result<Vec<String>, String> {
        let mut files = Vec::new();
        for entry in fs::read_dir(self.git.path_of(folder)).map_err(reason)? {
            let entry = entry.map_err(reason)?;
            if entry.file_name() == ".git" {
                return Ok(vec![format!("{folder}/")]); // a repository of its own, as a whole
            }
            let path = format!("{folder}/{}", text_of(entry.file_name().as_encoded_bytes()));
            if entry.file_type().map_err(reason)?.is_dir() {
                files.extend(self.files_in(&path)?);
            } else {
                files.push(path);
            }
        }
        Ok(files)
    }

    /// The tree `now` with a part of it as it is in `earlier`.
    fn tree_with(
        &self,
        now: &str,
        earlier: &str,
        part: Part,
        from: &str,
    ) -> Result<String, String> {
        let (kept, taken): (&str, Vec<&str>) = match part {
            Part::Everything => return Ok(earlier.to_owned()),
            Part::Instrument => (earlier, vec![SONGS, OPEN_SONG]),
            Part::Path(path) => (now, vec![path.trim_end_matches('/')]),
        };
        let other = if kept == now { earlier } else { now };
        let git = &self.git;
        git.clear_apart();
        git.feed_apart(&["read-tree", kept], "")?;
        for path in taken {
            let found = git.run(&["ls-tree", "-r", "-z", "--full-tree", other, "--", path])?;
            if found.is_empty() && matches!(part, Part::Path(_)) {
                git.clear_apart();
                return Err(format!("There is no {:?} in {from}.", path));
            }
            let gone = git.feed_apart(&["ls-files", "-z", "--", &literal(path)], "")?;
            // A file may be where one of its folders goes.
            let above: String = match found.is_empty() {
                true => String::new(),
                false => folders_of(path)
                    .map(|folder| format!("\0{folder}"))
                    .collect(),
            };
            let gone = gone + &above;
            let gone = gone.trim_start_matches('\0');
            git.feed_apart(&["update-index", "-z", "--force-remove", "--stdin"], gone)?;
            git.feed_apart(&["update-index", "-z", "--index-info"], &found)?;
        }
        let tree = git.feed_apart(&["write-tree"], "");
        git.clear_apart();
        tree
    }

    /// Puts thousands of small files of git's into few, and removes nothing. Goes on by itself.
    pub fn tidy(&self) {
        let found = self.git.run(&["count-objects"]).unwrap_or_default();
        let count = found.split(' ').next().and_then(|count| count.parse().ok());
        if count.unwrap_or(0) >= TIDY_FROM {
            self.git.leave(&[
                "maintenance",
                "run",
                "--quiet",
                "--task=loose-objects",
                "--task=incremental-repack",
            ]);
        }
    }

    /// Takes a file or a folder out of every snapshot and version, and out of git's store.
    /// This alone rewrites what was recorded. If it is interrupted, the same again finishes it.
    pub fn forget(&self, path: &str) -> Result<Forgotten, String> {
        let _lock = self.git.lock()?;
        let git = &self.git;
        let versions = self.versions()?;
        let Some(head) = git.find(TIMELINE) else {
            return Err("Nothing of this studio is recorded yet.".into());
        };
        let mut old: Vec<&str> = vec![&head];
        old.extend(versions.iter().map(|version| version.id.as_str()));
        let words = ["rev-list", "--topo-order", "--reverse", "--parents"];
        let printed = git.run(&[&words[..], &old].concat())?;
        let ours = self.ours(&old)?;
        let mut renamed: HashMap<String, String> = HashMap::new();
        let mut trees: HashMap<String, String> = HashMap::new();
        let mut done = Forgotten::default();
        let mut held_by_it = BTreeSet::new();
        for line in printed.lines() {
            let (commit, parents) = line.split_once(' ').unwrap_or((line, ""));
            let tree = self.tree_of(commit)?;
            let without = match trees.get(&tree) {
                Some(known) => known.clone(),
                None => self.tree_without(&tree, path, &mut held_by_it)?,
            };
            trees.insert(tree.clone(), without.clone());
            if without != tree && ours.contains(commit) {
                done.snapshots += 1;
            }
            let is_new = |parent: &str| renamed.get(parent).is_some_and(|new| new != parent);
            if without == tree && !parents.split(' ').any(is_new) {
                renamed.insert(commit.to_owned(), commit.to_owned());
                continue;
            }
            let text = git.run(&["cat-file", "commit", commit])?;
            let (top, message) = text.split_once("\n\n").unwrap_or((&text, ""));
            let swap = |id: &str| renamed.get(id).map_or(id, String::as_str).to_owned();
            let top: Vec<String> = top
                .lines()
                .map(|line| match line.split_once(' ') {
                    Some(("tree", _)) => format!("tree {without}"),
                    Some(("parent", id)) => format!("parent {}", swap(id)),
                    _ => line.to_owned(),
                })
                .collect();
            // Another snapshot that this one names has another name now.
            let message: Vec<String> = message
                .split('\n')
                .map(|line| match line.strip_prefix(RESTORED_FROM) {
                    Some(from) => {
                        format!(
                            "{RESTORED_FROM}: {}",
                            swap(from.trim_start_matches([':', ' ']))
                        )
                    }
                    None => line.to_owned(),
                })
                .collect();
            let text = format!("{}\n\n{}\n", top.join("\n"), message.join("\n"));
            let made = git.feed(&["hash-object", "-t", "commit", "-w", "--stdin"], &text)?;
            renamed.insert(commit.to_owned(), made);
        }
        let unfinished = git.shared_file(UNFINISHED);
        if trees.iter().all(|(before, after)| before == after) {
            if unfinished.exists() {
                return self.finish(path, done);
            }
            return Err(format!("No snapshot and no version holds {path:?}."));
        }
        let mut moves = format!("start\nupdate {TIMELINE} {} {head}\n", renamed[&head]);
        let mut notes = Vec::new();
        for version in &versions {
            let tree = self.tree_of(&version.snapshot)?;
            if trees.get(&tree).is_some_and(|after| *after != tree) {
                done.versions += 1;
            }
            let tag = git.run(&["cat-file", "tag", &version.id])?;
            let rest = tag.split_once('\n').map_or("", |(_, rest)| rest);
            let text = format!("object {}\n{rest}\n", renamed[&version.snapshot]);
            let made = git.feed(&["hash-object", "-t", "tag", "-w", "--stdin"], &text)?;
            moves += &format!("update refs/tags/{} {made} {}\n", version.name, version.id);
            if !version.note.is_empty() {
                // Before the versions move, as one without its note would have lost it.
                git.run(&["notes", NOTES, "copy", "--force", &version.id, &made])?;
                notes.push(version.id.as_str());
            }
        }
        let mut kept_out = self.kept_out()?;
        kept_out.extend(held_by_it.iter().map(|(id, file)| KeptOut {
            path: path.to_owned(),
            id: id.clone(),
            file: file.clone(),
        }));
        let kept_out: BTreeSet<_> = kept_out.into_iter().collect();
        let text: String = kept_out
            .iter()
            .map(|one| format!("{}\0{}\0{}\0", one.path, one.id, one.file))
            .collect();
        write_whole(&git.shared_file(KEPT_OUT), &bytes_of(&text)).map_err(reason)?;
        let words = ["rev-list", "--objects", "--no-object-names"];
        let mut list = fs::read_to_string(&unfinished).unwrap_or_default();
        list += &git.run(&[&words[..], &old].concat())?;
        for (id, _) in held_by_it {
            list += &format!("\n{FORGOTTEN}{id}");
        }
        fs::write(unfinished, list + "\n").map_err(reason)?;
        // All of them or none.
        git.feed(&["update-ref", "--stdin"], &(moves + "prepare\ncommit\n"))?;
        for before in notes {
            git.run(&["notes", NOTES, "remove", "--ignore-missing", before])?;
        }
        self.finish(path, done)
    }

    /// Takes what no snapshot and no version holds any more out of git's store.
    fn finish(&self, path: &str, mut done: Forgotten) -> Result<Forgotten, String> {
        let git = &self.git;
        let held = |error: String| {
            format!(
                "{error} It is out of every snapshot and version, and still in git's store. Do the same again to finish."
            )
        };
        // So that it is left out should it change. If that cannot be written, it stays as the musician has it.
        let _ = keep_out(git, path);
        done.is_let_in = is_let_in(git, path)?;
        let listed = self.clear_lists()?;
        let unfinished = git.shared_file(UNFINISHED);
        let list = fs::read_to_string(&unfinished).map_err(reason)?;
        let (forgotten, before): (Vec<&str>, Vec<&str>) =
            list.lines().partition(|line| line.starts_with(FORGOTTEN));
        self.erase(&before, listed).map_err(held)?;
        let ids: Vec<&str> = forgotten
            .iter()
            .map(|id| &id[FORGOTTEN.len_utf8()..])
            .collect();
        let found = git.feed(&["cat-file", "--batch-check"], &(ids.join("\n") + "\n"))?;
        let named = ["log", "--all", "--max-count=1", "--format=%H", "--"];
        let named = git.run(&[&named[..], &[&literal(path)]].concat())?;
        done.is_held = !named.is_empty() || found.lines().any(|line| !line.ends_with(" missing"));
        fs::remove_file(unfinished).map_err(reason)?;
        Ok(done)
    }

    /// Takes what was forgotten out of the timeline's lists of files, in every folder that shares the
    /// repository. Gives the objects that they still name, which the next snapshot may hold.
    fn clear_lists(&self) -> Result<HashSet<String>, String> {
        let git = &self.git;
        let kept_out = self.kept_out()?;
        let known: HashSet<_> = kept_out.iter().map(|one| (&*one.id, &*one.file)).collect();
        let mut named = HashSet::new();
        for list in git.timeline_lists() {
            let mut gone = String::new();
            let printed = git.feed_list(&list, &["ls-files", "-z", "--stage"], "")?;
            for line in printed.split_terminator('\0') {
                let (top, file) = line.split_once('\t').unwrap_or_default();
                let id = top.split(' ').nth(1).unwrap_or_default();
                if known.contains(&(id, file)) {
                    gone.extend([file, "\0"]);
                } else {
                    named.insert(id.to_owned());
                }
            }
            let drop = ["update-index", "-z", "--force-remove", "--stdin"];
            git.feed_list(&list, &drop, &gone)?;
        }
        Ok(named)
    }

    /// Those of a list of commits and all before them that are snapshots.
    fn ours(&self, tips: &[&str]) -> Result<HashSet<String>, String> {
        let ours = format!("--committer={EMAIL}");
        let words = [&["rev-list", ours.as_str()][..], tips].concat();
        Ok(self.git.run(&words)?.lines().map(str::to_owned).collect())
    }

    /// Adds what the path holds there to `held`.
    fn tree_without(
        &self,
        tree: &str,
        path: &str,
        held: &mut BTreeSet<(String, String)>,
    ) -> Result<String, String> {
        let git = &self.git;
        git.clear_apart();
        git.feed_apart(&["read-tree", tree], "")?;
        let gone = git.feed_apart(&["ls-files", "-z", "--", &literal(path)], "")?;
        if gone.is_empty() {
            git.clear_apart();
            return Ok(tree.to_owned());
        }
        // Each is `<mode> <id> <stage>`, a tab and the name.
        let listed = git.feed_apart(&["ls-files", "-z", "--stage", "--", &literal(path)], "")?;
        held.extend(listed.split('\0').filter_map(|line| {
            let (top, file) = line.split_once('\t')?;
            Some((top.split(' ').nth(1)?.to_owned(), file.to_owned()))
        }));
        git.feed_apart(&["update-index", "-z", "--force-remove", "--stdin"], &gone)?;
        let without = git.feed_apart(&["write-tree"], "");
        git.clear_apart();
        without
    }

    /// Deletes those of a list of objects that nothing leads to any more, and nothing else, such as a
    /// commit that no name leads to and the musician may still want to find.
    fn erase(&self, before: &[&str], listed: HashSet<String>) -> Result<(), String> {
        let git = &self.git;
        let words = ["rev-list", "--objects", "--no-object-names"];
        let by = ["--all", "--reflog", "--indexed-objects"];
        // Also by what the musician has staged, in this folder and in others of the same repository.
        let held = git.run_on_own(&[&words[..], &by].concat())?;
        let held: HashSet<&str> = held.lines().collect();
        let is_gone = |id: &&&str| !held.contains(**id) && !listed.contains(**id);
        let gone: BTreeSet<_> = before.iter().filter(is_gone).collect();
        // A list of commits that git keeps to be quick, which would still name the old ones.
        let lists = ["commit-graph", "commit-graphs"]
            .map(|name| git.shared_file("objects/info").join(name));
        let _ = (fs::remove_file(&lists[0]), fs::remove_dir_all(&lists[1]));
        // Out of the packs, where no single object can be deleted.
        git.run_on_own(&["repack", "-A", "-d", "--quiet"])?;
        for id in gone {
            let (folder, file) = id.split_at(2);
            let path = git.shared_file("objects").join(folder).join(file);
            if path.exists() {
                // git leaves them read-only, which some systems do not delete.
                fs::remove_file(path).map_err(reason)?;
            }
        }
        Ok(())
    }

    /// The bytes of the files that the newest snapshot has and the one before it did not, or
    /// not so.
    pub fn sizes_of_newest(&self) -> Result<Vec<(String, u64)>, String> {
        let words = [
            "diff-tree",
            "--root",
            "--no-commit-id",
            "-r",
            "-z",
            "--name-only",
            "--diff-filter=d",
            TIMELINE,
        ];
        let size = |file: String| {
            let bytes = fs::metadata(self.git.path_of(&file)).map_or(0, |found| found.len());
            (file, bytes)
        };
        Ok(names(&self.git.run(&words)?)
            .into_iter()
            .map(size)
            .collect())
    }
}

fn records(printed: &str) -> impl Iterator<Item = &str> {
    printed
        .split('\x1e')
        .filter(|record| !record.trim().is_empty())
}

fn names(printed: &str) -> Vec<String> {
    let names = printed.split('\0').filter(|name| !name.is_empty());
    names.map(str::to_owned).collect()
}

/// Adds rules that leave a path out of the snapshots to come, if it is still there.
fn keep_out(git: &Git, path: &str) -> Result<(), String> {
    if fs::symlink_metadata(git.path_of(path)).is_err() {
        return Ok(());
    }
    let (folder, name) = in_folder(path);
    add_rule(git, "", path, false)?;
    // Another rule may let it in again. The last one in the folder that it lies in counts most.
    match is_let_in(git, path)? {
        true => add_rule(git, folder, name, true),
        false => Ok(()),
    }
}

/// Whether no rule leaves a path out that is there.
fn is_let_in(git: &Git, path: &str) -> Result<bool, String> {
    git.clear_apart();
    let words = ["ls-files", "-z", "--others", RULES, "--", &literal(path)];
    Ok(!git.feed_apart(&words, "")?.is_empty())
}

/// The line of a `.gitignore` that leaves a path out.
fn rule_against(path: &str) -> Vec<u8> {
    let mut rule = String::from("/");
    for letter in path.chars() {
        if "*?[\\ ".contains(letter) {
            rule.push('\\');
        }
        // No rule holds the end of a line, and `?` stands for any letter.
        rule.push(if matches!(letter, '\n' | '\r') {
            '?'
        } else {
            letter
        });
    }
    bytes_of(&rule)
}

fn has_line(text: &[u8], line: &[u8]) -> bool {
    text.split(|byte| *byte == b'\n').any(|one| one == line)
}

/// Writes a file so that it is never there in part, whatever stops it.
fn write_whole(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let apart = file.with_extension("new");
    let mut written = fs::File::create(&apart)?;
    written.write_all(bytes)?;
    written.sync_all()?;
    fs::rename(apart, file)
}

/// Adds a rule against a path to the `.gitignore` of a folder, or only if it is not there yet.
fn add_rule(git: &Git, folder: &str, path: &str, is_last: bool) -> Result<(), String> {
    let rule = rule_against(path);
    let file = git.path_of(folder).join(IGNORE);
    if file.is_symlink() {
        return Err("git reads no rules through a link.".into()); // and what it leads to is someone else's
    }
    let mut rules = match fs::read(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        read => read.map_err(reason)?,
    };
    if !is_last && has_line(&rules, &rule) {
        return Ok(());
    }
    if !rules.is_empty() && !rules.ends_with(b"\n") {
        rules.push(b'\n');
    }
    rules.extend([&rule[..], b"\n"].concat());
    fs::write(file, rules).map_err(reason)
}

/// The folder that a path lies in, and its name there.
fn in_folder(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Files as git reads a list of them.
fn ended(files: &[&str]) -> String {
    files.iter().flat_map(|file| [*file, "\0"]).collect()
}

/// The folders that a file is in, the outermost first.
fn folders_of(file: &str) -> impl Iterator<Item = &str> {
    file.match_indices('/').map(|(at, _)| &file[..at])
}

/// A path that git takes as it is written, whatever letters it has.
fn literal(path: &str) -> String {
    format!(":(top,literal){path}")
}

fn first_line(message: &str) -> &str {
    message.lines().next().unwrap_or_default()
}

/// The day of a number of seconds since 1970, as `2027-01-31`.
fn date(seconds: i64) -> String {
    // Counts in eras of 400 years that begin on 1 March, so that a leap day ends its year.
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::date;

    #[test]
    fn a_date_is_the_calendars() {
        for (seconds, day) in [
            (0, "1970-01-01"),
            (951_782_399, "2000-02-28"),
            (951_782_400, "2000-02-29"),
            (1_798_761_600, "2027-01-01"),
            (-1, "1969-12-31"),
        ] {
            assert_eq!(date(seconds), day);
        }
    }
}

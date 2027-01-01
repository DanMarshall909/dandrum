//! What `dandrum-studio` does with a studio's history when it is asked in a terminal, by the
//! musician or an agent. A host that has the studio open applies what these change.

use std::path::{Component, Path};

use crate::description::FILE;
use crate::git::name_of;
use crate::history::{Changes, History, NAMED_FILES, Part, Snapshot, Version};

/// The commands that `run` knows, with what each is given.
pub const USAGE: &str = "  \
  dandrum-studio save <folder> [message]            makes a version of it
  dandrum-studio versions <folder>                  lists the versions
  dandrum-studio timeline <folder>                  lists every change that was recorded
  dandrum-studio changes <folder>                   shows what is new since the last version
  dandrum-studio restore <folder> <which> [path]    brings back a version or a snapshot, or one file or song of it
  dandrum-studio restore <folder> <which> --instrument    the same of all but the songs
  dandrum-studio note <folder> <version> <text>     adds a note to a version
  dandrum-studio forget <folder> <path> <path>      takes a file out of all that was ever recorded";

const INSTRUMENT: &str = "--instrument";
/// The letters of a snapshot's name that are shown.
const SHOWN: usize = 10;

/// Does one command, whose words are as `text_of` gives them, and gives what to print, or why it was not done. Nothing if it is none of
/// these commands or is given the wrong words.
pub fn run(words: &[&str]) -> Option<Result<String, String>> {
    Some(match *words {
        ["save", folder] => open(folder).and_then(|history| save(&history, "")),
        ["save", folder, message] => open(folder).and_then(|history| save(&history, message)),
        ["versions", folder] => open(folder)
            .and_then(|history| history.versions())
            .map(|all| versions(&all)),
        ["timeline", folder] => open(folder)
            .and_then(|history| history.snapshots())
            .map(|all| match all.len() {
                0 => "Nothing is recorded yet.".to_owned(),
                _ => snapshots(&all),
            }),
        ["changes", folder] => open(folder)
            .and_then(|history| Ok((history.changes()?, history.left_out()?)))
            .map(|(found, left_out)| {
                [changes(&found)]
                    .into_iter()
                    .chain(same_as_forgotten(&left_out))
            })
            .map(|parts| parts.collect::<Vec<_>>().join("\n\n")),
        ["restore", folder, which] => restore(folder, which, Part::Everything),
        ["restore", folder, which, INSTRUMENT] => restore(folder, which, Part::Instrument),
        ["restore", folder, which, path] => {
            within(folder, path).and_then(|path| restore(folder, which, Part::Path(&path)))
        }
        ["note", folder, version, text] => open(folder)
            .and_then(|history| history.note(version, text))
            .map(|()| format!("The note was added to {version}.")),
        ["forget", folder, path] => within(folder, path).and_then(|path| Err(unconfirmed(&path))),
        ["forget", folder, path, again] => forget(folder, path, again),
        _ => return None,
    })
}

/// The history of a studio, and of no other repository.
fn open(folder: &str) -> Result<History, String> {
    let folder = name_of(folder);
    let folder = Path::new(&folder);
    if folder.is_dir() && !folder.join(FILE).is_file() {
        return Err(format!(
            "{} is no studio, as it has no {FILE}.",
            folder.display()
        ));
    }
    History::open(folder)
}

/// A path as git has it: from the studio's folder, with `/` between its parts.
fn within(folder: &str, path: &str) -> Result<String, String> {
    let inner = Path::new(path)
        .strip_prefix(folder)
        .unwrap_or(Path::new(path));
    let mut parts = Vec::new();
    for part in inner.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy()),
            Component::CurDir => {}
            _ => return Err(format!("{path:?} is not a path within the studio.")),
        }
    }
    if parts.is_empty() {
        return Err("Name a file or a folder within the studio.".into());
    }
    Ok(parts.join("/"))
}

fn save(history: &History, message: &str) -> Result<String, String> {
    let version = history.save(message)?;
    let mut told = format!("Saved as {}.", version.name);
    for folder in history.repositories_within()? {
        told += &format!("\n{}", not_held(&folder));
    }
    if let Some(text) = same_as_forgotten(&history.left_out()?) {
        told += &format!("\n{text}");
    }
    Ok(told)
}

/// What there is to know of a repository within the studio.
pub fn not_held(folder: &str) -> String {
    format!(
        "{folder} is a git repository of its own, so no snapshot and no version of the studio holds what is in it."
    )
}

/// What there is to know of files that are left out as they hold just what was forgotten, if there are any.
pub fn same_as_forgotten(files: &[String]) -> Option<String> {
    let named = files.iter().take(NAMED_FILES).cloned().collect::<Vec<_>>();
    let others = match files.len().saturating_sub(NAMED_FILES) {
        0 => String::new(),
        more => format!(" and {}", counted(more, "other file")),
    };
    (!files.is_empty()).then(|| {
        format!(
            "Not recorded, as it holds just what was forgotten under its name: {}{others}. It is recorded once it changes.",
            named.join(", ")
        )
    })
}

fn restore(folder: &str, which: &str, part: Part) -> Result<String, String> {
    let changed = open(folder)?.restore(which, part)?;
    if changed.is_empty() {
        return Ok(format!("All is as it was in {which} already."));
    }
    Ok(format!(
        "Brought back from {which}:\n{}\nWhat was there before is in the timeline.",
        listed(&changed)
    ))
}

fn unconfirmed(path: &str) -> String {
    format!(
        "This takes {path} out of every snapshot and version, and nothing brings it back. To confirm, give the path twice."
    )
}

fn forget(folder: &str, path: &str, again: &str) -> Result<String, String> {
    if path != again {
        return Err(format!(
            "Nothing was changed, as the paths differ: {path} and {again}."
        ));
    }
    let path = within(folder, path)?;
    let done = open(folder)?.forget(&path)?;
    let mut told = format!(
        "{path} was taken out of {} and {}.",
        counted(done.snapshots, "snapshot"),
        counted(done.versions, "version")
    );
    if Path::new(&name_of(folder)).join(name_of(&path)).exists() {
        told += match done.is_let_in {
            false => {
                " The file itself is still in the folder, and .gitignore now keeps it out of what is recorded."
            }
            true => {
                " The file itself is still in the folder. It is not recorded as it is, but would be once it changes, as no rule could be \
                      added to .gitignore. Move it out of the studio."
            }
        };
    }
    if done.is_held {
        told += " STILL IN GIT: something that Dandrum does not change holds the same content. That is a commit or tag of \
                 your own, something staged or stashed, git's record of where a branch once was (its reflog), a pack marked \
                 to be kept, or another file with the same content. Do not share this repository before that is gone too.";
    }
    told += " Copies of the studio elsewhere still have it.";
    Ok(told)
}

fn counted(count: usize, thing: &str) -> String {
    format!("{count} {thing}{}", if count == 1 { "" } else { "s" })
}

fn listed(files: &[String]) -> String {
    let lines: Vec<_> = files.iter().map(|file| format!("  {file}")).collect();
    lines.join("\n")
}

/// Text whose lines after the first are set in.
fn set_in(text: &str) -> String {
    text.trim().replace('\n', "\n    ")
}

fn versions(all: &[Version]) -> String {
    if all.is_empty() {
        return "There are no versions yet.".into();
    }
    let shown = |version: &Version| {
        let mut text = format!(
            "{}  {}\n    {}",
            version.time,
            version.name,
            set_in(&version.message)
        );
        if !version.note.is_empty() {
            text += &format!("\n    Note: {}", set_in(&version.note));
        }
        text
    };
    all.iter().map(shown).collect::<Vec<_>>().join("\n")
}

fn snapshots(all: &[Snapshot]) -> String {
    let shown = |snapshot: &Snapshot| {
        format!(
            "{}  {}  {}",
            snapshot.time,
            &snapshot.id[..SHOWN],
            snapshot.reason
        )
    };
    all.iter().map(shown).collect::<Vec<_>>().join("\n")
}

fn changes(found: &Changes) -> String {
    let since = match &found.since {
        Some(version) => format!("the version {} ({})", version.name, version.time),
        None => "the first snapshot, as there is no version yet".to_owned(),
    };
    if found.files.is_empty() && found.snapshots.is_empty() {
        return format!("Nothing has changed since {since}.");
    }
    let parts = [
        ("Files", listed(&found.files)),
        ("Snapshots", snapshots(&found.snapshots)),
        ("Differences", found.differences.clone()),
    ];
    let shown = parts.iter().filter(|(_, text)| !text.is_empty());
    let shown: Vec<_> = shown
        .map(|(name, text)| format!("{name}\n{text}"))
        .collect();
    format!("Since {since}:\n\n{}", shown.join("\n\n"))
}

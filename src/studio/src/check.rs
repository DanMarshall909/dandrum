//! Looks for all that a studio needs on this computer, and changes nothing.

use std::path::Path;
use std::process::Command;
use std::{env, fs};

use crate::git::Git;
use crate::history::TIMELINE;

/// Where a studio's runtime says which Node it accepts, in its `package.json`.
const PACKAGE: &str = "package.json";
/// Is there once the runtime's parts are installed.
const INSTALLED: &str = "node_modules/vite/package.json";
/// All lines of the timeline.
const LINES: &str = "refs/studio/*:refs/studio/*";
/// Parts of the names of folders that a cloud service keeps the same on several computers.
const SYNCED: [&str; 8] = [
    "dropbox",
    "onedrive",
    "google drive",
    "googledrive",
    "icloud",
    "mobile documents",
    "cloudstorage",
    "nextcloud",
];

/// What the host knows that this cannot find out.
pub struct Host<'a> {
    /// The program that keeps versions.
    pub git: &'a str,
    /// The program that it would run as Node, by its path or its name.
    pub node: &'a str,
    /// Dandrum's `web/studio-runtime`.
    pub runtime: &'a Path,
    /// The audio outputs there are, by their names.
    pub audio: &'a [&'a str],
}

/// What was found, a line for each need, and whether nothing is missing.
#[derive(Debug, PartialEq)]
pub struct Report {
    pub text: String,
    pub is_complete: bool,
}

/// What one need gave: what was found, or what is wrong and what puts it right.
type Found = Result<String, (String, String)>;

pub fn check(studio: Option<&Path>, host: &Host) -> Report {
    let needs = [
        ("git", git(host.git)),
        ("Node", node(host)),
        ("Runtime", runtime(host.runtime)),
        ("Audio", audio(host.audio)),
    ];
    let is_complete = needs.iter().all(|(_, found)| found.is_ok());
    let mut lines: Vec<String> = needs
        .into_iter()
        .map(|(name, found)| match found {
            Ok(what) => format!("found    {name}: {what}"),
            Err((wrong, fix)) => format!("MISSING  {name}: {wrong}\n         {fix}"),
        })
        .collect();
    let warnings = studio.map(warnings).unwrap_or_default();
    lines.extend(warnings.iter().map(|warning| format!("warning  {warning}")));
    Report {
        text: lines.join("\n"),
        is_complete,
    }
}

/// What a program prints on its first line.
fn first_line(program: &str, word: &str) -> Option<String> {
    let done = Command::new(program).arg(word).output().ok()?;
    let text = String::from_utf8_lossy(&done.stdout);
    let line = text.lines().next().filter(|_| done.status.success())?;
    Some(line.trim().to_owned())
}

/// A system's own way to install a program.
fn install(linux: &str, mac: &str, windows: &str) -> String {
    let ways = [("windows", windows), ("macos", mac)];
    let here = ways.iter().find(|(system, _)| *system == env::consts::OS);
    let command = here.map_or(linux, |(_, way)| way);
    format!("To install it: {command}")
}

fn git(program: &str) -> Found {
    first_line(program, "--version").ok_or_else(|| {
        (
            "versions of a studio are kept with it, and it is not installed.".into(),
            install(
                "sudo apt install git",
                "xcode-select --install",
                "winget install Git.Git",
            ),
        )
    })
}

/// The first two numbers in a text such as `v22.19.0` or `>=18`.
fn version(text: &str) -> (u32, u32) {
    let mut numbers = text
        .split(|letter: char| !letter.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(0));
    (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0))
}

fn node(host: &Host) -> Found {
    let package = fs::read_to_string(host.runtime.join(PACKAGE)).unwrap_or_default();
    let package: serde_json::Value = serde_json::from_str(&package).unwrap_or_default();
    let oldest = package["engines"]["node"].as_str().unwrap_or_default();
    let found = first_line(host.node, "--version");
    let wrong = match found {
        Some(found) if version(&found) >= version(oldest) => {
            return Ok(format!("{found} ({})", host.node));
        }
        Some(found) => format!("{} is {found}, and a studio needs {oldest}.", host.node),
        None => format!(
            "a studio's script and pages run in it, and \"{}\" does not run. A studio needs {oldest}.",
            host.node
        ),
    };
    let linux =
        "sudo snap install node --classic --channel=22/stable (or nvm install 22, if you use nvm)";
    let fix = install(
        linux,
        "brew install node",
        "winget install OpenJS.NodeJS.LTS",
    );
    Err((
        wrong,
        format!(
            "{fix}\n         If it is installed where that does not find it, set DANDRUM_NODE to its full path."
        ),
    ))
}

fn runtime(folder: &Path) -> Found {
    let shown = folder.display();
    if !folder.join(PACKAGE).is_file() {
        let fix =
            "Get Dandrum's repository back to where it was built, or build it again where it is.";
        return Err((format!("{shown} is not there."), fix.into()));
    }
    if !folder.join(INSTALLED).is_file() {
        return Err((
            "its parts are not installed.".into(),
            format!("To install them: npm ci --prefix \"{shown}\""),
        ));
    }
    Ok(shown.to_string())
}

fn audio(outputs: &[&str]) -> Found {
    match outputs {
        [] => Err((
            "no output was found, so nothing can be heard. A render needs none.".into(),
            "Connect one, or look in the system's sound settings.".into(),
        )),
        [one] => Ok((*one).to_owned()),
        // A system may name dozens, most of them ways to reach one sound card.
        [first, others @ ..] => Ok(format!("{first} and {} more", others.len())),
    }
}

/// What may lose a studio's work later on, though it plays.
fn warnings(studio: &Path) -> Vec<String> {
    let mut all = Vec::new();
    let shown = studio.display();
    let whole = studio.canonicalize().unwrap_or_else(|_| studio.to_owned());
    let synced = whole.components().find_map(|part| {
        let name = part.as_os_str().to_string_lossy();
        let small = name.to_lowercase();
        let is_synced = SYNCED.iter().any(|service| small.contains(service));
        is_synced.then(|| name.into_owned())
    });
    if let Some(service) = synced {
        all.push(format!(
            "{shown} is in {service}. A service that syncs the folder can damage the studio's history. \
             Keep the studio elsewhere, and push it to a git remote to have it on two computers."
        ));
    }
    // A folder with no repository, or no git, is told of by what needs it.
    let Ok(git) = Git::open(studio) else {
        return all;
    };
    let remotes = git.run(&["remote"]).unwrap_or_default();
    for remote in remotes.lines() {
        let setting = format!("remote.{remote}.push");
        let pushed = git
            .run(&["config", "--get-all", &setting])
            .unwrap_or_default();
        let is_sent = |rule: &str| {
            let from = rule.trim_start_matches('+').split(':').next().unwrap_or("");
            from == TIMELINE || from == "refs/*" || LINES.starts_with(&format!("{from}:"))
        };
        if pushed.lines().any(is_sent) {
            continue;
        }
        let add = |rule| format!("git -C \"{shown}\" config --add {setting} \"{rule}\"");
        // Once one rule is set, git no longer pushes the branch without another.
        let branch = pushed.is_empty().then(|| add("HEAD") + " && ");
        all.push(format!(
            "{remote} receives only the versions that you push, and not the timeline of every change. To add it:\n         \
             {}{}",
            branch.unwrap_or_default(),
            add(LINES)
        ));
    }
    all
}

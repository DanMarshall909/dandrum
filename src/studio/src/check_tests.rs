use std::fs;
use std::path::Path;
use std::process::Command;

use crate::check::{Host, Report, check};
use crate::test_folder::{TestFolder, command_of, git_command};

/// A runtime that is installed, whose Node is a program that says this version.
struct Computer(TestFolder);

impl Computer {
    fn new() -> Self {
        let folder = TestFolder::new();
        folder.save("package.json", r#"{ "engines": { "node": ">=18.3" } }"#);
        folder.save("node_modules/vite/package.json", "{}");
        let computer = Self(folder);
        computer.has_node("v22.19.0");
        computer
    }

    fn has_node(&self, version: &str) {
        self.0.save("node", &format!("#!/bin/sh\necho {version}\n"));
        let made = Command::new("chmod").arg("+x").arg(self.node()).status();
        assert!(made.unwrap().success());
    }

    fn node(&self) -> String {
        self.0.path().join("node").to_str().unwrap().to_owned()
    }

    fn check(&self, studio: Option<&Path>) -> Report {
        let node = self.node();
        check(studio, &self.host(&node, &["Speakers", "Headphones"]))
    }

    fn host<'a>(&'a self, node: &'a str, audio: &'a [&'a str]) -> Host<'a> {
        Host {
            git: "git",
            node,
            runtime: self.0.path(),
            audio,
        }
    }
}

fn git(folder: &Path, words: &[&str]) {
    let done = git_command().args(words).current_dir(folder).status();
    assert!(done.unwrap().success());
}

#[test]
fn all_is_there() {
    let computer = Computer::new();
    let report = computer.check(None);
    assert!(report.is_complete, "{}", report.text);
    for part in [
        "git: git version",
        "Node: v22.19.0",
        "Runtime: ",
        "Audio: Speakers and 1 more",
    ] {
        assert!(
            report.text.contains(&format!("found    {part}")),
            "{}",
            report.text
        );
    }
    assert_eq!(report.text.lines().count(), 4);
}

#[test]
fn node_is_missing() {
    let computer = Computer::new();
    let report = check(None, &computer.host("no-such-node", &["Speakers"]));
    assert!(!report.is_complete);
    for part in [
        "MISSING  Node",
        "no-such-node",
        "To install it: ",
        "found    git",
        "found    Runtime",
        "found    Audio",
    ] {
        assert!(report.text.contains(part), "{part}: {}", report.text);
    }
}

#[test]
fn node_is_too_old() {
    let computer = Computer::new();
    for (version, is_enough) in [
        ("v18.2.9", false),
        ("v18.3.0", true),
        ("v9.9.9", false),
        ("v100.0.0", true),
    ] {
        computer.has_node(version);
        let report = computer.check(None);
        assert_eq!(report.is_complete, is_enough, "{}", report.text);
        assert!(report.text.contains(version));
        assert_eq!(
            report.text.contains("needs >=18.3"),
            !is_enough,
            "{}",
            report.text
        );
    }
}

#[test]
fn the_runtime_or_the_sound_card_is_missing() {
    let computer = Computer::new();
    fs::remove_dir_all(computer.0.path().join("node_modules")).unwrap();
    let report = check(None, &computer.host("git", &[])); // which has a version as well
    for part in ["MISSING  Runtime", "npm ci --prefix", "MISSING  Audio"] {
        assert!(report.text.contains(part), "{part}: {}", report.text);
    }
    fs::remove_file(computer.0.path().join("package.json")).unwrap();
    assert!(computer.check(None).text.contains("is not there"));
}

#[test]
fn a_remote_without_the_timeline() {
    let computer = Computer::new();
    let studio = TestFolder::new();
    let folder = studio.path();
    assert!(
        computer.check(Some(folder)).is_complete,
        "no repository yet"
    );
    git(folder, &["init", "--quiet"]);
    let warns = || {
        let report = computer.check(Some(folder));
        assert!(report.is_complete, "a warning is nothing missing");
        report
            .text
            .lines()
            .skip(4)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(warns(), [""; 0]);
    git(
        folder,
        &[
            "remote",
            "add",
            "origin",
            "https://example.com/night-bus.git",
        ],
    );
    let config = || fs::read_to_string(folder.join(".git/config")).unwrap();
    let before = config();
    let told = warns();
    assert!(
        told[0].contains("origin receives only the versions"),
        "{told:?}"
    );
    assert_eq!(config(), before, "it changes nothing");

    let ran = command_of("sh").args(["-c", told[1].trim()]).status();
    assert!(ran.unwrap().success());
    assert_eq!(warns(), [""; 0], "the command that it gives is enough");

    git(
        folder,
        &["remote", "add", "backup", "https://example.com/other.git"],
    );
    git(folder, &["config", "remote.backup.push", "refs/tags/*"]);
    let told = warns();
    assert!(
        told[0].contains("backup receives") && !told[1].contains("HEAD"),
        "{told:?}"
    );
}

#[test]
fn the_timeline_travels_once_the_remote_is_set() {
    let computer = Computer::new();
    let studio = TestFolder::new();
    let remote = TestFolder::new();
    let folder = studio.path();
    git(remote.path(), &["init", "--quiet", "--bare", "bare"]);
    let bare = remote.path().join("bare");
    git(folder, &["init", "--quiet"]);
    git(folder, &["add", "--all"]);
    git(
        folder,
        &[
            "-c",
            "user.name=Me",
            "-c",
            "user.email=me@example.com",
            "commit",
            "--quiet",
            "--message=Mine",
        ],
    );
    git(folder, &["remote", "add", "origin", bare.to_str().unwrap()]);
    crate::history::History::open(folder)
        .unwrap()
        .begin()
        .unwrap();
    let text = computer.check(Some(folder)).text;
    let ran = command_of("sh")
        .args(["-c", text.lines().last().unwrap().trim()])
        .status();
    assert!(ran.unwrap().success());
    git(folder, &["push", "--quiet", "origin"]);
    let held = git_command()
        .arg("for-each-ref")
        .current_dir(&bare)
        .output()
        .unwrap();
    let held = String::from_utf8(held.stdout).unwrap();
    assert!(
        held.contains("refs/studio/timeline/main") && held.contains("refs/heads/"),
        "{held}"
    );
}

#[test]
fn a_folder_that_a_service_syncs() {
    let computer = Computer::new();
    let home = TestFolder::new();
    let studio = home.path().join("OneDrive - Home/night-bus");
    for folder in [studio.clone(), home.path().join("Dropbox/not-there")] {
        let _ = (folder == studio).then(|| fs::create_dir_all(&folder).unwrap());
        let report = computer.check(Some(&folder));
        assert!(
            report.is_complete && report.text.contains("warning  "),
            "{}",
            report.text
        );
    }
}

#[test]
fn git_is_missing() {
    let computer = Computer::new();
    let node = computer.node();
    let mut host = computer.host(&node, &["Speakers"]);
    host.git = "no-such-git";
    let report = check(None, &host);
    assert!(
        !report.is_complete && report.text.contains("MISSING  git"),
        "{}",
        report.text
    );
}

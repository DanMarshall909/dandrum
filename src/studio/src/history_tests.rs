use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{Git, bytes_of, text_of};
use crate::history::{History, Part, Snapshot, TIMELINE};
use crate::test_folder::{TestFolder, git_command};

const PATCH: &str = "patches/bass.yaml";
const SCRIPT: &str = "script/main.ts";

/// git as the person uses it.
fn git(folder: &Path, words: &[&str]) -> String {
    let done = git_command()
        .args(["-c", "user.name=Me", "-c", "user.email=me@example.com"])
        .args(["-c", "protocol.file.allow=always"])
        .args(words)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(
        done.status.success() || words[0] == "merge",
        "{words:?}: {done:?}"
    );
    String::from_utf8(done.stdout).unwrap().trim().to_owned()
}

/// A studio that is a repository with one commit on its branch.
fn repository() -> (TestFolder, History) {
    let studio = TestFolder::new();
    studio.save(".gitignore", "log/\nrender/\n");
    git(studio.path(), &["init", "--quiet", "--initial-branch=main"]);
    git(studio.path(), &["add", "--all"]);
    git(studio.path(), &["commit", "--quiet", "--message=Mine"]);
    let history = History::open(studio.path()).unwrap();
    (studio, history)
}

/// Every file there is but git's own, with what it holds.
fn files(folder: &Path) -> Vec<(PathBuf, String)> {
    fn add(folder: &Path, top: &Path, all: &mut Vec<(PathBuf, String)>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.ends_with(".git") {
                continue;
            }
            if path.is_dir() {
                add(&path, top, all);
            } else {
                let text = String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned();
                all.push((path.strip_prefix(top).unwrap().to_owned(), text));
            }
        }
    }
    let mut all = Vec::new();
    add(folder, folder, &mut all);
    all.sort();
    all
}

fn ids(history: &History) -> Vec<String> {
    let mut ids: Vec<_> = history
        .snapshots()
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect();
    ids.reverse();
    ids
}

#[test]
fn going_back_in_time_keeps_every_snapshot() {
    let (studio, history) = repository();
    history.begin().unwrap();
    let mut made = ids(&history);
    let mut states = Vec::new();
    for change in 1..=5 {
        studio.save(PATCH, &format!("change {change}"));
        studio.save(&format!("songs/verse/{change}.yaml"), "[1]");
        let snapshot = history.record().unwrap().unwrap();
        assert_eq!(
            snapshot.reason,
            format!("Changed {PATCH}, songs/verse/{change}.yaml")
        );
        made.push(snapshot.id);
        states.push(files(studio.path()));
        assert_eq!(ids(&history), made, "nothing before it is changed");
    }
    let version = history.save("All five").unwrap();
    assert_eq!(
        version.snapshot, made[5],
        "nothing had changed since the last"
    );

    let changed = history.restore(&made[2], Part::Everything).unwrap();
    assert_eq!(files(studio.path()), states[1]);
    assert_eq!(
        changed,
        [
            PATCH,
            "songs/verse/3.yaml",
            "songs/verse/4.yaml",
            "songs/verse/5.yaml"
        ]
    );
    let after = ids(&history);
    assert_eq!(after[..6], made, "all are still there, in their order");
    assert_eq!(after.len(), 7);
    assert_eq!(
        history.snapshots().unwrap()[0].from.as_ref(),
        Some(&made[2])
    );
    assert_eq!(history.versions().unwrap(), [version]);

    history.restore(&made[5], Part::Everything).unwrap();
    assert_eq!(files(studio.path()), states[4], "a restore is undone");
}

#[test]
fn what_is_as_it_was_is_not_recorded_again() {
    let (studio, history) = repository();
    assert_eq!(history.snapshots().unwrap(), []);
    assert!(history.record().unwrap().is_some());
    assert_eq!(history.record().unwrap(), None);
    studio.save("log/today.txt", "hello");
    studio.save("render/mix.wav", "noise");
    assert_eq!(history.record().unwrap(), None, "left out");
}

#[test]
fn a_state_before_a_mistake_can_be_brought_back() {
    let (studio, history) = repository();
    studio.save(SCRIPT, "works");
    history.record().unwrap();
    studio.save(SCRIPT, "wrong");
    let before = ids(&history).pop().unwrap();
    history.restore(&before, Part::Path(SCRIPT)).unwrap();
    assert_eq!(
        fs::read_to_string(studio.path().join(SCRIPT)).unwrap(),
        "works"
    );
    let newest = &history.snapshots().unwrap()[1];
    history.restore(&newest.id, Part::Everything).unwrap();
    assert_eq!(
        fs::read_to_string(studio.path().join(SCRIPT)).unwrap(),
        "wrong",
        "what was there was recorded before it was replaced"
    );
}

#[test]
fn the_persons_own_git_is_untouched() {
    let (studio, history) = repository();
    let folder = studio.path();
    git(folder, &["checkout", "--quiet", "-b", "other"]);
    studio.save(SCRIPT, "theirs");
    git(folder, &["commit", "--quiet", "--all", "--message=Theirs"]);
    git(folder, &["checkout", "--quiet", "main"]);
    studio.save(SCRIPT, "ours");
    git(folder, &["commit", "--quiet", "--all", "--message=Ours"]);
    git(folder, &["merge", "other"]);
    studio.save("staged.txt", "staged");
    git(folder, &["add", "staged.txt"]);
    let fail = "#!/bin/sh\nexit 1\n";
    for hook in [
        "pre-commit",
        "reference-transaction",
        "post-index-change",
        "post-checkout",
    ] {
        let path = folder.join(".git/hooks").join(hook);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, fail).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let state = || {
        [
            fs::read(folder.join(".git/index")).unwrap(),
            fs::read(folder.join(".git/HEAD")).unwrap(),
            fs::read(folder.join(".git/MERGE_HEAD")).unwrap(),
            fs::read(folder.join(".git/config")).unwrap(),
            fs::read(folder.join(".git/refs/heads/main")).unwrap(),
        ]
    };
    let before = state();
    history.begin().unwrap();
    studio.save(PATCH, "changed");
    history.record().unwrap().unwrap();
    history.save("In the middle of a merge").unwrap();
    let first = ids(&history)[0].clone();
    history.restore(&first, Part::Path(PATCH)).unwrap();
    assert!(before == state(), "the branch, the staging and the merge");
}

#[test]
fn only_the_studios_own_rules_leave_files_out() {
    let (studio, history) = repository();
    studio.save(".git/info/exclude", "*.wav\n");
    let theirs = studio.path().join(".git/theirs");
    studio.save(".git/theirs", "*.wav\n");
    git(
        studio.path(),
        &["config", "core.excludesFile", theirs.to_str().unwrap()],
    );
    studio.save("kick.wav", "sound");
    history.record().unwrap().unwrap();
    let held = || git(studio.path(), &["ls-tree", "-r", "--name-only", TIMELINE]);
    assert!(held().contains("kick.wav"));
    studio.save(".gitignore", "*.wav\n");
    history.record().unwrap().unwrap();
    assert!(
        !held().contains("kick.wav"),
        "left out once its own rules say so"
    );
    assert!(studio.path().join("kick.wav").exists());
}

#[test]
fn a_repository_within_the_studio_is_left_alone() {
    let (studio, history) = repository();
    studio.save("songs/shared/steps.yaml", "[1]");
    git(
        &studio.path().join("songs/shared"),
        &["init", "--quiet", "--initial-branch=main"],
    );
    studio.save(PATCH, "changed");
    assert!(history.record().unwrap().is_some());
    assert_eq!(history.repositories_within().unwrap(), ["songs/shared/"]);
    studio.save(".gitignore", "songs/shared/\n");
    assert!(
        history.repositories_within().unwrap().is_empty(),
        "left out on purpose"
    );
}

#[test]
fn files_come_go_and_change_their_kind() {
    let (studio, history) = repository();
    studio.save("odd name \"é\".yaml", "1");
    studio.save("thing", "a file");
    history.record().unwrap().unwrap();
    let before = files(studio.path());
    fs::remove_file(studio.path().join("odd name \"é\".yaml")).unwrap();
    fs::remove_file(studio.path().join("thing")).unwrap();
    studio.save("thing/inside", "now a folder");
    history.record().unwrap().unwrap();
    let first = ids(&history)[0].clone();
    history.restore(&first, Part::Everything).unwrap();
    assert_eq!(files(studio.path()), before);
}

#[test]
fn a_save_is_one_version() {
    let (studio, history) = repository();
    history.begin().unwrap();
    let branch = git(studio.path(), &["rev-parse", "main"]);
    studio.save(PATCH, "warmer");
    studio.save(SCRIPT, "swings");
    let version = history
        .save("Bass follows the new chords; hats swing harder\n\nMore.")
        .unwrap();
    assert!(
        version.name.ends_with("-bass-follows-the-new-chords"),
        "{}",
        version.name
    );
    let today = git(
        studio.path(),
        &["log", "-1", "--format=%cd", "--date=short", &version.name],
    );
    assert!(version.name.starts_with(&today));
    assert_eq!(
        version.message,
        "Bass follows the new chords; hats swing harder\n\nMore."
    );
    assert_eq!(history.versions().unwrap(), std::slice::from_ref(&version));
    for (file, text) in [(PATCH, "warmer"), (SCRIPT, "swings")] {
        let held = format!("{}:{file}", version.name);
        assert_eq!(git(studio.path(), &["show", &held]), text);
    }
    assert_eq!(git(studio.path(), &["rev-parse", "main"]), branch);
}

#[test]
fn versions_have_names_of_their_own() {
    let (studio, history) = repository();
    let mut saved = Vec::new();
    for text in ["one", "two", "three"] {
        studio.save(PATCH, text);
        saved.push(history.save("Verse works").unwrap());
    }
    assert_eq!(saved[1].name, format!("{}-2", saved[0].name));
    assert_eq!(saved[2].name, format!("{}-3", saved[0].name));
    assert_eq!(history.versions().unwrap().len(), 3);
    let wordless = history.save("♥").unwrap();
    assert!(wordless.name.ends_with("-save"));
    git(studio.path(), &["tag", "light"]);
    git(
        studio.path(),
        &["tag", "--annotate", "--message=Out", "v1.0"],
    );
    assert_eq!(
        history.versions().unwrap().len(),
        4,
        "a mark without a message is no version"
    );
}

#[test]
fn a_version_travels_with_what_led_to_it() {
    let (studio, history) = repository();
    history.begin().unwrap();
    for change in ["one", "two"] {
        studio.save(PATCH, change);
        history.record().unwrap();
    }
    let version = history.save("Ready").unwrap();
    let remote = TestFolder::new();
    git(
        remote.path(),
        &["init", "--quiet", "--bare", "--initial-branch=main", "bare"],
    );
    let bare = remote.path().join("bare");
    let (bare, tag) = (
        bare.to_str().unwrap(),
        format!("refs/tags/{}", version.name),
    );
    git(studio.path(), &["push", "--quiet", bare, "main", &tag]);
    git(remote.path(), &["clone", "--quiet", bare, "clone"]);
    let clone = remote.path().join("clone");
    let cloned = History::open(&clone).unwrap();
    assert_eq!(cloned.versions().unwrap(), std::slice::from_ref(&version));
    let before = git(&clone, &["log", "--format=%s", &version.name]);
    assert_eq!(
        before,
        format!("Changed {PATCH}\nChanged {PATCH}\nOpened\nMine")
    );

    let changes = cloned.changes().unwrap();
    assert_eq!(
        (changes.files, changes.snapshots),
        (vec![PATCH.to_owned()], vec![])
    );

    // The branch is as it was before any of them, so the copy is not the newest version.
    assert_eq!(
        cloned.begin().unwrap().newer,
        None,
        "nor is it any older version"
    );
    cloned.restore(&version.name, Part::Everything).unwrap();
    assert_eq!(fs::read_to_string(clone.join(PATCH)).unwrap(), "two");
}

#[test]
fn an_older_version_says_that_there_is_a_newer() {
    let (studio, history) = repository();
    let first = history.save("First").unwrap();
    studio.save(PATCH, "later");
    let second = history.save("Second").unwrap();
    assert_eq!(history.begin().unwrap().newer, None);
    history.restore(&first.name, Part::Everything).unwrap();
    let before = files(studio.path());
    assert_eq!(history.begin().unwrap().newer, Some(second));
    assert_eq!(files(studio.path()), before, "the files are left");
    studio.save(PATCH, "my own way");
    assert_eq!(
        history.begin().unwrap().newer,
        None,
        "it is no older version now"
    );
}

#[test]
fn a_part_is_brought_back_and_the_rest_left() {
    let (studio, history) = repository();
    let save_all = |text: &str| {
        for file in [
            PATCH,
            SCRIPT,
            "songs/verse/steps.yaml",
            "songs/chorus/steps.yaml",
            "data/settings.yaml",
            "data/open-song.txt",
        ] {
            studio.save(file, text);
        }
    };
    let now = |file: &str| fs::read_to_string(studio.path().join(file)).unwrap();
    save_all("old");
    studio.save("songs/verse/gone.yaml", "old");
    let old = history.save("Old").unwrap().name;
    let all_new = || {
        save_all("new");
        let _ = fs::remove_file(studio.path().join("songs/verse/gone.yaml"));
        studio.save("songs/verse/added.yaml", "new");
    };

    all_new();
    history.restore(&old, Part::Path(PATCH)).unwrap();
    assert_eq!((now(PATCH), now(SCRIPT)), ("old".into(), "new".into()));

    all_new();
    let changed = history.restore(&old, Part::Path("songs/verse/")).unwrap();
    assert_eq!(
        changed,
        [
            "songs/verse/added.yaml",
            "songs/verse/gone.yaml",
            "songs/verse/steps.yaml"
        ]
    );
    assert!(!studio.path().join("songs/verse/added.yaml").exists());
    for (file, text) in [
        ("songs/verse/steps.yaml", "old"),
        ("songs/verse/gone.yaml", "old"),
        ("songs/chorus/steps.yaml", "new"),
        (SCRIPT, "new"),
        (PATCH, "new"),
    ] {
        assert_eq!(now(file), text, "{file}");
    }

    all_new();
    history.restore(&old, Part::Instrument).unwrap();
    for (file, text) in [
        (PATCH, "old"),
        (SCRIPT, "old"),
        ("data/settings.yaml", "old"),
        ("data/open-song.txt", "new"),
        ("songs/verse/steps.yaml", "new"),
        ("songs/verse/added.yaml", "new"),
        ("songs/chorus/steps.yaml", "new"),
    ] {
        assert_eq!(now(file), text, "{file}");
    }
    assert!(!studio.path().join("songs/verse/gone.yaml").exists());

    let before = files(studio.path());
    for (from, part, reason) in [
        (
            "yesterday",
            Part::Everything,
            "no version or snapshot \"yesterday\"",
        ),
        ("--all", Part::Everything, "no version or snapshot"),
        (
            &*old,
            Part::Path("patches/lead.yaml"),
            "no \"patches/lead.yaml\" in",
        ),
    ] {
        let refusal = history.restore(from, part).unwrap_err();
        assert!(refusal.contains(reason), "{refusal}");
    }
    assert_eq!(files(studio.path()), before);
}

#[test]
fn a_file_that_no_snapshot_holds_is_not_written_over() {
    let (studio, history) = repository();
    studio.save("take.wav", "first take");
    let old = history.save("With a take").unwrap().name;
    studio.save(".gitignore", "*.wav\n");
    studio.save("take.wav", "the good one");
    let refusal = history.restore(&old, Part::Everything).unwrap_err();
    assert!(
        refusal.contains("take.wav would be written over"),
        "{refusal}"
    );
    let take = fs::read_to_string(studio.path().join("take.wav")).unwrap();
    assert_eq!(take, "the good one");
    assert!(history.record().is_ok());
}

#[test]
fn the_sizes_of_what_is_new() {
    let (studio, history) = repository();
    history.begin().unwrap();
    studio.save("take.wav", "12345");
    history.record().unwrap();
    assert_eq!(
        history.sizes_of_newest().unwrap(),
        [("take.wav".to_owned(), 5)]
    );
    fs::remove_file(studio.path().join("take.wav")).unwrap();
    history.record().unwrap();
    assert_eq!(history.sizes_of_newest().unwrap(), []);
}

#[test]
fn what_is_missing_is_said() {
    let studio = TestFolder::new();
    let refusal = |opened: Result<Git, String>| opened.err().unwrap();
    assert!(refusal(Git::open(studio.path())).contains("git init"));
    let no_git = refusal(Git::open_with("no-such-git", studio.path()));
    assert!(no_git.contains("needs git"), "{no_git}");
    let no_program = refusal(Git::open_with(
        studio.path().join(PATCH).to_str().unwrap(),
        studio.path(),
    ));
    assert!(no_program.contains("cannot be started"), "{no_program}");
}

#[test]
fn a_studio_within_another_repository_is_not_recorded_there() {
    let (outer, _) = repository();
    let inner = outer.path().join("songs");
    fs::create_dir_all(&inner).unwrap();
    assert!(History::open(&inner).err().unwrap().contains("of its own"));
}

#[test]
fn two_that_record_at_once_both_do() {
    let (studio, _) = repository();
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let studio = &studio;
            scope.spawn(move || {
                let history = History::of(Git::open(studio.path()).unwrap());
                for change in 0..5 {
                    studio.save(&format!("{writer}.txt"), &change.to_string());
                    history.record().unwrap();
                }
            });
        }
    });
    let held = git(studio.path(), &["ls-tree", "--name-only", TIMELINE]);
    for writer in 0..4 {
        assert!(held.contains(&format!("{writer}.txt")));
    }
}

#[test]
fn what_changed_since_the_last_version() {
    let (studio, history) = repository();
    studio.save(PATCH, "level: 1\n");
    studio.save(SCRIPT, "one\n");
    let version = history.save("Start").unwrap();
    let none = history.changes().unwrap();
    assert_eq!((none.files.len(), none.snapshots.len()), (0, 0));
    for round in 2..=3 {
        for file in [PATCH, SCRIPT] {
            studio.save(file, &format!("level: {round}\n"));
            history.record().unwrap();
        }
    }
    let found = history.changes().unwrap();
    assert_eq!(found.since, Some(version));
    assert_eq!(found.files, [PATCH, SCRIPT]);
    assert_eq!(found.snapshots.len(), 4);
    for line in ["-level: 1", "+level: 3", "-one"] {
        assert!(found.differences.contains(line), "{}", found.differences);
    }
    studio.save("new.txt", "not recorded yet");
    assert_eq!(history.changes().unwrap().files, ["new.txt", PATCH, SCRIPT]);
}

#[test]
fn what_changed_when_there_is_no_version() {
    let (studio, history) = repository();
    assert_eq!(history.changes().unwrap().files.len(), 0);
    history.begin().unwrap();
    studio.save(PATCH, "warmer");
    history.record().unwrap();
    let found = history.changes().unwrap();
    assert_eq!(found.since, None);
    assert_eq!(
        (found.files, found.snapshots.len()),
        (vec![PATCH.to_owned()], 1)
    );
}

#[test]
fn a_save_with_no_message_names_the_files() {
    let (studio, history) = repository();
    history.save("Start").unwrap();
    studio.save(PATCH, "warmer");
    history.record().unwrap();
    let version = history.save(" \n").unwrap();
    assert_eq!(version.message, format!("Changed {PATCH}"));
    assert_eq!(
        history.save("").unwrap().message,
        "Saved with no changes",
        "there is a version to go back to all the same"
    );
}

#[test]
fn a_note_leaves_the_version_as_it_is() {
    let (studio, history) = repository();
    let first = history.save("First").unwrap();
    studio.save(PATCH, "later");
    let second = history.save("Second").unwrap();
    history.note(&first.name, "The bass is in A.").unwrap();
    history.note(&first.name, "Slower than it seems.").unwrap();
    let mut noted = first.clone();
    noted.note = "The bass is in A.\n\nSlower than it seems.".into();
    assert_eq!(history.versions().unwrap(), [second, noted]);
    let refusal = history.note("2020-01-01-lost", "?").unwrap_err();
    assert!(refusal.contains(&first.name), "{refusal}");
    assert_eq!(history.record().unwrap(), None, "and nothing else");
}

/// Everything that git still has, with names or without.
fn objects(folder: &Path) -> Vec<String> {
    let found = git(
        folder,
        &[
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname)",
        ],
    );
    found.lines().map(str::to_owned).collect()
}

#[test]
fn a_file_is_taken_out_of_all_history() {
    const SAMPLE: &str = "samples/odd [name].wav";
    let (studio, history) = repository();
    let folder = studio.path();
    studio.save("lost.txt", "a commit that no name leads to");
    git(folder, &["add", "lost.txt"]);
    git(folder, &["commit", "--quiet", "--message=Lost"]);
    let lost = git(folder, &["rev-parse", "HEAD"]);
    git(folder, &["reset", "--quiet", "--hard", "HEAD^"]);
    git(folder, &["reflog", "expire", "--expire=now", "--all"]);

    history.begin().unwrap();
    studio.save(SAMPLE, "may not be shared");
    studio.save("samples/odd n.wav", "may be");
    let blob = git(folder, &["hash-object", SAMPLE]);
    for change in 0..39 {
        studio.save(PATCH, &format!("change {change}"));
        history.record().unwrap().unwrap();
        if change == 20 {
            let first = history.save("Halfway").unwrap();
            history.note(&first.name, "Good.").unwrap();
        }
    }
    let third = ids(&history)[3].clone();
    history.restore(&third, Part::Path(PATCH)).unwrap();
    history.save("All of it\n\nWith more to say.").unwrap();
    git(folder, &["gc", "--quiet"]); // as the musician may, so that it is in a pack
    let branch = git(folder, &["rev-parse", "main"]);

    let before = history.snapshots().unwrap();
    let versions = history.versions().unwrap();

    let done = history.forget(SAMPLE).unwrap();
    assert_eq!((done.snapshots, done.versions), (40, 2));
    assert!(!done.is_held);

    let after = history.snapshots().unwrap();
    assert_eq!(after.len(), 41);
    for (before, after) in before.iter().zip(&after) {
        assert_eq!((&before.time, &before.reason), (&after.time, &after.reason));
        assert!(!git(folder, &["ls-tree", "-r", &after.id]).contains("odd [name]"));
    }
    assert_eq!(
        after[0].from,
        Some(after[40 - 3].id.clone()),
        "a snapshot still names the one that it came from"
    );
    let now = history.versions().unwrap();
    for (before, after) in versions.iter().zip(&now) {
        assert_eq!(
            (&before.name, &before.time, &before.message, &before.note),
            (&after.name, &after.time, &after.message, &after.note)
        );
    }
    assert_eq!(now.len(), 2);
    let all = objects(folder);
    assert!(!all.contains(&blob), "it is not in git's store either");
    assert!(all.contains(&lost), "what else has no name is left");
    assert_eq!(git(folder, &["rev-parse", "main"]), branch);
    git(folder, &["fsck", "--no-dangling"]);

    assert!(folder.join(SAMPLE).exists(), "the file is the musician's");
    studio.save(PATCH, "goes on");
    let next = history.record().unwrap().unwrap();
    let files = git(folder, &["ls-tree", "-r", "--name-only", &next.id]);
    assert!(
        !files.contains("odd [name]") && files.contains("odd n.wav"),
        "{files}"
    );
    let refusal = history.forget(SAMPLE).unwrap_err();
    assert!(refusal.contains("No snapshot"), "{refusal}");
}

#[test]
fn every_other_file_is_as_it_was_when_one_is_taken_out() {
    let (studio, history) = repository();
    let folder = studio.path();
    studio.save("secret/key.txt", "a");
    git(folder, &["add", "--all"]);
    git(folder, &["commit", "--quiet", "--message=Theirs"]);
    history.begin().unwrap();
    for change in 0..5 {
        studio.save(SCRIPT, &format!("{change}"));
        studio.save("secret/key.txt", &format!("{change}"));
        history.record().unwrap();
    }
    let held = || {
        let all = history.snapshots().unwrap();
        let read = |one: &Snapshot| {
            let text = git(folder, &["ls-tree", "-r", &one.id]);
            let files = text.lines().filter(|line| !line.contains("secret/"));
            files.map(str::to_owned).collect::<Vec<_>>()
        };
        all.iter().map(read).collect::<Vec<_>>()
    };
    let before = held();
    let branch = git(folder, &["rev-parse", "main"]);
    let done = history.forget("secret").unwrap();
    assert!(done.is_held, "which is told and not changed");
    let after = held();
    assert_eq!(after.len(), 6);
    assert_eq!(after.iter().zip(&before).filter(|(a, b)| a == b).count(), 6);
    assert!(after[5].iter().all(|file| !file.contains("secret")));
    assert_eq!(git(folder, &["rev-parse", "main"]), branch);
    assert_eq!(git(folder, &["show", "main:secret/key.txt"]), "a");
}

#[test]
fn nothing_is_forgotten_where_nothing_is_recorded() {
    let (_studio, history) = repository();
    assert!(history.forget(PATCH).unwrap_err().contains("recorded yet"));
}

#[test]
fn many_small_files_are_put_together() {
    let (studio, history) = repository();
    for change in 0..2100 {
        studio.save(&format!("many/{change}.txt"), &change.to_string());
    }
    history.begin().unwrap();
    let before = ids(&history);
    history.tidy();
    let packs = studio.path().join(".git/objects/pack");
    let has_pack = || {
        fs::read_dir(&packs).is_ok_and(|all| {
            all.flatten()
                .any(|file| file.path().extension().is_some_and(|end| end == "pack"))
        })
    };
    for _ in 0..1000 {
        if has_pack() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(has_pack());
    assert_eq!(ids(&history), before);
    // It goes on by itself, and the folder is not taken away under it.
    let lock = studio.path().join(".git/objects/maintenance.lock");
    while lock.exists() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn what_is_forgotten_is_kept_out_by_one_rule() {
    let (studio, history) = repository();
    let rules = || fs::read_to_string(studio.path().join(".gitignore")).unwrap();
    for file in ["one.wav", "two.wav"] {
        studio.save(file, "sound");
    }
    history.begin().unwrap();
    studio.save(".gitignore", "log/"); // with no end to its last line
    history.forget("one.wav").unwrap();
    assert_eq!(rules(), "log/\n/one.wav\n");
    studio.save(".gitignore", "log/\n/two.wav\n");
    history.forget("two.wav").unwrap();
    assert_eq!(rules(), "log/\n/two.wav\n", "it was there already");
}

#[test]
fn what_lies_where_a_file_is_brought_back_is_not_lost() {
    for (earlier, now) in [("takes", "takes/deep/t.wav"), ("takes/x/y", "takes")] {
        let (studio, history) = repository();
        studio.save(earlier, "then");
        let old = history.save("Then").unwrap().name;
        fs::remove_dir_all(studio.path().join("takes"))
            .or_else(|_| fs::remove_file(studio.path().join("takes")))
            .unwrap();
        studio.save(".gitignore", "/takes\n");
        studio.save(now, "the good one");
        for part in [Part::Everything, Part::Path(earlier)] {
            let refusal = history.restore(&old, part).unwrap_err();
            assert!(
                refusal.contains(&format!("{now} would be written over")),
                "{refusal}"
            );
        }
        let held = fs::read_to_string(studio.path().join(now)).unwrap();
        assert_eq!(held, "the good one");

        studio.save(".gitignore", "");
        history.restore(&old, Part::Path(earlier)).unwrap();
        let back = fs::read_to_string(studio.path().join(earlier)).unwrap();
        assert_eq!(back, "then", "once a snapshot holds what is there");
    }
}

#[test]
fn a_message_is_kept_as_it_was_written() {
    let (_studio, history) = repository();
    let text = "#2: faster bass\n\n# and louder";
    let version = history.save(text).unwrap();
    assert_eq!(version.message, text);
    history.note(&version.name, text).unwrap();
    assert_eq!(history.versions().unwrap()[0].note, text);
}

#[test]
#[cfg(unix)]
fn a_name_that_is_no_text_is_recorded_and_brought_back() {
    use std::os::unix::ffi::OsStrExt;
    let odd = b"caf\xe9 \xff.wav";
    let (studio, history) = repository();
    let path = studio.path().join(std::ffi::OsStr::from_bytes(odd));
    fs::write(&path, "sound").unwrap();
    let old = history.save("With it").unwrap().name;
    assert_eq!(history.sizes_of_newest().unwrap().len(), 1);
    fs::remove_file(&path).unwrap();
    history.restore(&old, Part::Everything).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "sound");

    let done = history.forget(&text_of(odd)).unwrap();
    assert_eq!((done.versions, done.is_held), (1, false));
    let rules = fs::read(studio.path().join(".gitignore")).unwrap();
    assert!(rules.ends_with(b"\n/caf\xe9\\ \xff.wav\n"), "{rules:?}");
    assert_eq!(
        history.record().unwrap().map(|made| made.from),
        None.or(Some(None))
    );
}

#[test]
fn every_name_becomes_text_and_is_itself_again() {
    for name in [
        &b"plain"[..],
        "caf\u{e9}".as_bytes(),
        b"\xff\xfe a",
        "\u{10ff41}".as_bytes(),
    ] {
        assert_eq!(bytes_of(&text_of(name)), name);
    }
    assert_eq!(text_of("caf\u{e9}".as_bytes()), "caf\u{e9}");
}

#[test]
fn the_studios_rules_are_kept_when_a_file_is_forgotten() {
    let (studio, history) = repository();
    studio.save("one.wav", "sound");
    studio.save("two\nsongs", "sound");
    history.begin().unwrap();
    let rules = studio.path().join(".gitignore");
    fs::write(&rules, b"# caf\xe9\nsecret.txt\n").unwrap();
    history.forget("one.wav").unwrap();
    history.forget("two\nsongs").unwrap();
    let now = fs::read(&rules).unwrap();
    assert_eq!(now, b"# caf\xe9\nsecret.txt\n/one.wav\n/two?songs\n");

    studio.save("three.wav", "sound");
    history.record().unwrap();
    fs::remove_file(&rules).unwrap();
    fs::create_dir(&rules).unwrap(); // as it is, no one can read it
    assert!(history.forget("three.wav").unwrap().is_let_in);
    fs::remove_dir(&rules).unwrap();
    history.record().unwrap();
    assert!(!rules.exists(), "only `forget` and a restore write rules");
}

/// A studio with a sample in one version, and the sample's name in git's store.
fn with_sample() -> (TestFolder, History, String) {
    let (studio, history) = repository();
    studio.save("odd.wav", "may not be shared");
    let version = history.save("With a sample").unwrap();
    history.note(&version.name, "Good.").unwrap();
    let blob = git(studio.path(), &["hash-object", "odd.wav"]);
    (studio, history, blob)
}

#[test]
fn what_the_musician_holds_of_a_forgotten_file_is_left_and_told() {
    type Holds = fn(&Path);
    let ways: [(&str, Holds); 4] = [
        ("staged", |folder| {
            git(folder, &["add", "odd.wav"]);
        }),
        ("in the reflog", |folder| {
            git(folder, &["add", "odd.wav"]);
            git(folder, &["commit", "--quiet", "--message=Oops"]);
            git(folder, &["reset", "--quiet", "HEAD^"]);
        }),
        ("stashed", |folder| {
            git(folder, &["stash", "--quiet", "--include-untracked"]);
        }),
        ("in a pack that is kept", |folder| {
            git(folder, &["gc", "--quiet"]);
            for entry in fs::read_dir(folder.join(".git/objects/pack")).unwrap() {
                fs::write(entry.unwrap().path().with_extension("keep"), "").unwrap();
            }
        }),
    ];
    for (way, hold) in ways {
        let (studio, history, blob) = with_sample();
        hold(studio.path());
        let done = history.forget("odd.wav").unwrap();
        assert!(done.is_held, "{way}");
        assert!(objects(studio.path()).contains(&blob), "{way}");
        git(studio.path(), &["fsck", "--no-dangling"]);
    }

    let (studio, history, _) = with_sample();
    git(studio.path(), &["add", "odd.wav"]);
    history.forget("odd.wav").unwrap();
    git(studio.path(), &["commit", "--quiet", "--message=Mine"]);
}

#[test]
fn a_log_of_every_name_holds_nothing_that_is_forgotten() {
    let (studio, history) = repository();
    git(
        studio.path(),
        &["config", "core.logAllRefUpdates", "always"],
    );
    studio.save("odd.wav", "may not be shared");
    history.save("With a sample").unwrap();
    assert!(!history.forget("odd.wav").unwrap().is_held);
}

#[test]
fn a_file_is_forgotten_in_a_second_folder_of_the_repository() {
    let (studio, _) = repository();
    let other = TestFolder::new();
    let folder = other.path().join("second");
    let words = ["worktree", "add", "--quiet", folder.to_str().unwrap()];
    git(studio.path(), &words);
    let history = History::open(&folder).unwrap();
    fs::write(folder.join("odd.wav"), "may not be shared").unwrap();
    let blob = git(&folder, &["hash-object", "odd.wav"]);
    history.save("With a sample").unwrap();
    assert!(!history.forget("odd.wav").unwrap().is_held);
    assert!(!objects(studio.path()).contains(&blob));
}

#[test]
fn the_musicians_own_tags_are_left() {
    let (studio, history, _) = with_sample();
    let folder = studio.path();
    let version = history.versions().unwrap()[0].name.clone();
    git(
        folder,
        &["tag", "--annotate", "--message=Out", "v1.0", &version],
    );
    let tag = git(folder, &["rev-parse", "v1.0"]);
    assert_eq!(history.versions().unwrap().len(), 1, "it is no version");
    let done = history.forget("odd.wav").unwrap();
    assert_eq!((done.versions, done.is_held), (1, true));
    assert_eq!(git(folder, &["rev-parse", "v1.0"]), tag);
    git(folder, &["cat-file", "-e", "v1.0:odd.wav"]);
}

#[test]
#[cfg(unix)]
fn what_was_interrupted_is_finished_by_the_same_again() {
    use std::os::unix::fs::PermissionsExt;
    for (word, has_moved) in [("copy", false), ("remove", true), ("repack", true)] {
        let (studio, history, blob) = with_sample();
        let folder = studio.path();
        let program = folder.join(".git/fails");
        let script = format!(
            "#!/bin/sh\nfor word in \"$@\"; do [ \"$word\" = {word} ] && exit 1; done\nexec git \"$@\"\n"
        );
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        // Another test that starts a program just now holds what this one wrote open for a moment.
        let open = || Git::open_with(program.to_str().unwrap(), folder);
        let mut opened = open();
        while opened.as_ref().is_err_and(|error| error.contains("busy")) {
            opened = open();
        }
        let failing = History::of(opened.unwrap());
        let refusal = failing.forget("odd.wav").unwrap_err();
        assert_eq!(
            refusal.contains("same again"),
            word == "repack",
            "{refusal}"
        );
        let versions = history.versions().unwrap();
        assert_eq!(versions[0].note, "Good.", "{word}");
        history.record().unwrap();
        let head = git(folder, &["ls-tree", "-r", "--name-only", TIMELINE]);
        assert_eq!(head.contains("odd.wav"), !has_moved, "{word}");

        let done = history.forget("odd.wav").unwrap();
        assert!(!done.is_held && !objects(folder).contains(&blob), "{word}");
        let refusal = history.forget("odd.wav").unwrap_err();
        assert!(refusal.contains("No snapshot"), "{refusal}");
        git(folder, &["fsck", "--no-dangling"]);
    }
}

#[test]
fn a_fresh_copy_of_an_older_version_says_that_there_is_a_newer() {
    let (studio, history) = repository();
    history.save("First").unwrap();
    studio.save(PATCH, "later");
    let second = history.save("Second").unwrap();
    let other = TestFolder::new();
    git(
        other.path(),
        &["clone", "--quiet", studio.path().to_str().unwrap(), "clone"],
    );
    let clone = other.path().join("clone");
    let before = files(&clone);
    let opened = History::open(&clone).unwrap().begin().unwrap();
    assert_eq!(opened.newer, Some(second));
    assert_eq!(files(&clone), before, "the files are left");
}

#[test]
#[cfg(unix)]
fn a_folder_that_becomes_a_link_is_recorded_as_one() {
    let (studio, history) = repository();
    let elsewhere = TestFolder::new();
    studio.save("kit/deep/a.wav", "sound");
    let old = history.save("Before").unwrap().name;
    let (kit, big) = (studio.path().join("kit"), elsewhere.path().join("big"));
    fs::rename(&kit, &big).unwrap();
    std::os::unix::fs::symlink(&big, &kit).unwrap();
    assert_eq!(history.changes().unwrap().files, ["kit", "kit/deep/a.wav"]);
    let linked = history.save("A link").unwrap().name;
    studio.save(PATCH, "later");
    assert!(history.record().unwrap().is_some(), "it goes on");

    fs::write(big.join("deep/a.wav"), "changed there").unwrap();
    history.restore(&old, Part::Everything).unwrap();
    assert!(!kit.is_symlink());
    assert_eq!(fs::read_to_string(kit.join("deep/a.wav")).unwrap(), "sound");
    let there = fs::read_to_string(big.join("deep/a.wav")).unwrap();
    assert_eq!(there, "changed there", "what the link led to is left");
    history.restore(&linked, Part::Everything).unwrap();
    assert!(kit.is_symlink());
}

#[test]
fn what_is_forgotten_stays_out_though_another_rule_lets_it_in() {
    for (rules, rule) in [
        (".gitignore", "/kit/odd.wav\n!odd.wav\n"),
        ("kit/.gitignore", "!odd.wav\n"),
    ] {
        let (studio, history) = repository();
        studio.save(rules, rule);
        studio.save("kit/odd.wav", "may not be shared");
        studio.save("kit/other.wav", "may be");
        // As the rule in the studio's folder is there already, with one after it that undoes it.
        history.save("With a sample").unwrap();
        assert!(!history.forget("kit/odd.wav").unwrap().is_held, "{rules}");
        for change in ["one", "two"] {
            studio.save(PATCH, change);
            history.record().unwrap().unwrap();
        }
        let names = ["log", "--all", "--format=", "--name-only"];
        let recorded = git(studio.path(), &names);
        assert!(!recorded.contains("odd.wav"), "{rules}: {recorded}");
        assert!(recorded.contains("kit/other.wav"), "{recorded}");
        git(studio.path(), &["fsck", "--no-dangling"]);
    }
}

#[test]
fn recording_goes_on_in_every_folder_after_one_forgot_a_file() {
    let (studio, first) = repository();
    let place = TestFolder::new();
    let folder = place.path().join("second");
    let words = ["worktree", "add", "--quiet", folder.to_str().unwrap()];
    git(studio.path(), &words);
    let second = History::open(&folder).unwrap();
    for (folder, history) in [(studio.path(), &first), (&folder, &second)] {
        fs::write(folder.join("odd.wav"), "may not be shared").unwrap();
        fs::write(folder.join("here.txt"), folder.to_str().unwrap()).unwrap();
        history.save("With a sample").unwrap();
    }
    for (forgets, other, folder) in [
        (&first, &second, &*folder),
        (&second, &first, studio.path()),
    ] {
        if forgets.forget("odd.wav").is_err() {
            continue; // the first has forgotten it for both
        }
        fs::write(folder.join("here.txt"), "changed").unwrap();
        other.save("Goes on").unwrap();
        forgets.save("So does this").unwrap();
    }
    let recorded = git(studio.path(), &["log", "--all", "--format=", "--name-only"]);
    assert!(!recorded.contains("odd.wav"), "{recorded}");
    git(studio.path(), &["fsck", "--no-dangling"]);
}

#[test]
fn a_new_file_that_holds_the_same_is_still_recorded() {
    let (studio, history, _) = with_sample();
    studio.save("copy.wav", "may not be shared");
    history.forget("odd.wav").unwrap();
    history.record().unwrap().unwrap();
    let held = git(studio.path(), &["show", &format!("{TIMELINE}:copy.wav")]);
    assert_eq!(held, "may not be shared");
}

#[test]
fn a_repository_that_is_in_the_way_is_named_as_one() {
    let (studio, history) = repository();
    studio.save("takes", "a file");
    let old = history.save("Then").unwrap().name;
    fs::remove_file(studio.path().join("takes")).unwrap();
    studio.save("takes/deep/steps.yaml", "[1]");
    git(&studio.path().join("takes/deep"), &["init", "--quiet"]);
    let refusal = history.restore(&old, Part::Everything).unwrap_err();
    assert!(
        refusal.starts_with("takes/deep/ would be") && refusal.contains("repository of its own"),
        "{refusal}"
    );
}

#[test]
fn a_folder_is_named_from_where_one_is() {
    let (studio, _) = repository();
    let here = std::env::current_dir().unwrap();
    let up = here.components().skip(1).map(|_| "..");
    let relative: PathBuf = up.collect();
    let relative = relative.join(studio.path().strip_prefix("/").unwrap());
    assert!(relative.is_relative());
    let history = History::open(&relative).unwrap();
    history.save("From elsewhere").unwrap();
    assert_eq!(history.versions().unwrap().len(), 1);
}

/// Every file that any snapshot, version or branch has held.
fn ever_recorded(folder: &Path) -> String {
    git(folder, &["log", "--all", "--format=", "--name-only"])
}

#[test]
fn an_older_state_does_not_bring_back_what_was_forgotten() {
    for part in [Part::Everything, Part::Instrument, Part::Path(".gitignore")] {
        let (studio, history, blob) = with_sample();
        let folder = studio.path();
        let old = history.versions().unwrap()[0].name.clone();
        studio.save(PATCH, "later");
        history.save("Later").unwrap();
        assert!(!history.forget("odd.wav").unwrap().is_held);

        history.restore(&old, part).unwrap();
        history.save("Goes on").unwrap();
        assert!(!ever_recorded(folder).contains("odd.wav"), "{part:?}");
        assert!(!objects(folder).contains(&blob), "{part:?}");
        let rules = fs::read_to_string(folder.join(".gitignore")).unwrap();
        assert!(rules.contains("/odd.wav\n"), "its rule is back: {rules}");
        assert!(folder.join("odd.wav").exists());
    }
}

#[test]
fn another_file_of_a_forgotten_ones_name_can_be_recorded() {
    let (studio, history, _) = with_sample();
    history.forget("odd.wav").unwrap();
    studio.save(".gitignore", "");
    studio.save("odd.wav", "one of my own");
    history.record().unwrap().unwrap();
    assert!(ever_recorded(studio.path()).contains("odd.wav"));
}

#[test]
fn a_forgotten_folder_stays_out_and_what_is_new_in_it_does_not() {
    let (studio, history) = repository();
    studio.save("kit/a.wav", "one");
    studio.save("kit/b.wav", "two");
    studio.save("kitchen.wav", "three");
    history.save("With a kit").unwrap();
    history.forget("kit").unwrap();
    assert!(history.left_out().unwrap().is_empty(), "a rule does it");
    studio.save(".gitignore", "");
    studio.save("kit/new.wav", "mine");
    history.record().unwrap();
    assert_eq!(history.left_out().unwrap(), ["kit/a.wav", "kit/b.wav"]);
    let head = git(studio.path(), &["ls-tree", "-r", "--name-only", TIMELINE]);
    assert!(!head.contains("kit/a.wav") && head.contains("kitchen.wav"));
    assert!(head.contains("kit/new.wav"));
}

#[test]
fn new_work_under_a_forgotten_name_is_recorded() {
    let (studio, history) = repository();
    studio.save("songs/demo/steps.yaml", "[]");
    history.save("A song").unwrap();
    fs::remove_dir_all(studio.path().join("songs/demo")).unwrap();
    history.forget("songs/demo").unwrap();

    studio.save("songs/demo/steps.yaml", "[]");
    history.save("Another song").unwrap();
    assert_eq!(history.left_out().unwrap(), ["songs/demo/steps.yaml"]);
    studio.save("songs/demo/steps.yaml", "[hours of work]");
    studio.save("songs/demo/bass.yaml", "more");
    let version = history.save("Worked on").unwrap();
    assert!(history.left_out().unwrap().is_empty());
    let rules = fs::read_to_string(studio.path().join(".gitignore")).unwrap_or_default();
    assert!(!rules.contains("demo"), "{rules}");

    fs::remove_dir_all(studio.path().join("songs/demo")).unwrap();
    history
        .restore(&version.name, Part::Path("songs/demo"))
        .unwrap();
    let steps = fs::read_to_string(studio.path().join("songs/demo/steps.yaml"));
    assert_eq!(steps.unwrap(), "[hours of work]");
}

#[test]
fn a_forgotten_file_that_has_changed_stays_out_when_an_older_state_is_brought_back() {
    for (file, folder_rules) in [("odd.wav", None), ("kit/odd.wav", Some("!odd.wav\n"))] {
        let (studio, history) = repository();
        if let Some(rules) = folder_rules {
            studio.save("kit/.gitignore", rules);
        }
        studio.save(file, "secret");
        let old = history.save("Old").unwrap();
        history.forget(file).unwrap();
        studio.save(file, "another secret");
        history.restore(&old.name, Part::Everything).unwrap();
        history.save("Goes on").unwrap();
        assert!(!ever_recorded(studio.path()).contains("odd.wav"), "{file}");
    }
}

#[test]
fn a_rule_that_the_musician_took_away_stays_away() {
    let (studio, history, _) = with_sample();
    let old = history.versions().unwrap()[0].name.clone();
    history.forget("odd.wav").unwrap();
    studio.save(".gitignore", "");
    studio.save("odd.wav", "one of my own");
    history.restore(&old, Part::Everything).unwrap();
    history.record().unwrap();
    assert!(ever_recorded(studio.path()).contains("odd.wav"));
}

#[test]
#[cfg(unix)]
fn a_forgotten_link_stays_out() {
    let (studio, history) = repository();
    std::os::unix::fs::symlink("/home/me/secret", studio.path().join("link")).unwrap();
    let old = history.save("With a link").unwrap();
    history.forget("link").unwrap();
    studio.save(".gitignore", "");
    history
        .restore(&old.name, Part::Path("studio.yaml"))
        .unwrap();
    history.record().unwrap();
    assert!(!ever_recorded(studio.path()).contains("link"));
}

#[test]
fn a_forgotten_file_stays_out_whatever_becomes_of_the_ends_of_its_lines() {
    const AUTO: &str = "* text=auto\n";
    for (before, after) in [("", AUTO), (AUTO, "")] {
        let (studio, history) = repository();
        studio.save(".gitattributes", before);
        studio.save("keys.txt", "one\r\ntwo\r\n");
        history.save("With keys").unwrap();
        history.forget("keys.txt").unwrap();
        studio.save(".gitignore", "");
        studio.save(".gitattributes", after);
        history.record().unwrap();
        assert!(
            !ever_recorded(studio.path()).contains("keys.txt"),
            "{after:?}"
        );
    }
}

#[test]
fn a_damaged_list_of_what_was_forgotten_is_told_and_nothing_recorded() {
    let (studio, history, _) = with_sample();
    history.forget("odd.wav").unwrap();
    studio.save(".gitignore", "");
    let list = studio.path().join(".git/studio-forgotten");
    let whole = fs::read(&list).unwrap();
    for damaged in [&whole[..whole.len() - 1], &whole[..3], &[]] {
        fs::write(&list, damaged).unwrap();
        let reason = history.record().unwrap_err();
        assert!(reason.contains("studio-forgotten"), "{reason}");
    }
    fs::remove_file(&list).unwrap();
    fs::create_dir(&list).unwrap();
    assert!(history.record().is_err(), "nor if it cannot be read");
    fs::remove_dir(&list).unwrap();
    fs::write(&list, whole).unwrap();
    history.record().unwrap();
    assert!(!ever_recorded(studio.path()).contains("odd.wav"));
}

#[test]
fn a_folder_that_was_away_does_not_bring_back_what_was_forgotten() {
    let (studio, first) = repository();
    let place = TestFolder::new();
    let (folder, away) = (place.path().join("second"), place.path().join("away"));
    let words = ["worktree", "add", "--quiet", folder.to_str().unwrap()];
    git(studio.path(), &words);
    let second = History::open(&folder).unwrap();
    fs::write(folder.join("odd.wav"), "may not be shared").unwrap();
    second.save("With a sample").unwrap();
    fs::rename(&folder, &away).unwrap();
    assert!(!first.forget("odd.wav").unwrap().is_held);
    fs::rename(&away, &folder).unwrap();
    fs::write(folder.join("new.txt"), "new").unwrap();
    second.save("Back").unwrap();
    let recorded = ever_recorded(studio.path());
    assert!(
        recorded.contains("new.txt") && !recorded.contains("odd.wav"),
        "{recorded}"
    );
    git(studio.path(), &["fsck", "--no-dangling"]);
}

#[test]
fn what_is_listed_and_not_yet_recorded_is_left_when_another_is_forgotten() {
    let (studio, history, _) = with_sample();
    studio.save("copy.wav", "may not be shared");
    studio.save("kit/a.wav", "sound");
    history.record().unwrap();
    git(&studio.path().join("kit"), &["init", "--quiet"]);
    studio.save("second.wav", "may not be shared");
    history.changes().unwrap(); // which lists it
    assert!(history.forget("odd.wav").unwrap().is_held, "by the copies");
    history.record().unwrap().unwrap();
    let head = git(studio.path(), &["ls-tree", "-r", "--name-only", TIMELINE]);
    for file in ["copy.wav", "second.wav", "kit/a.wav"] {
        assert!(head.contains(file), "{file} is in {head}");
    }
    git(studio.path(), &["fsck", "--no-dangling"]);
}

#[test]
#[cfg(unix)]
fn what_no_rule_leaves_out_is_forgotten_and_told() {
    let (studio, history, _) = with_sample();
    let rules = studio.path().join(".gitignore");
    let elsewhere = studio.path().join("rules");
    fs::rename(&rules, &elsewhere).unwrap();
    std::os::unix::fs::symlink("rules", &rules).unwrap(); // which git does not read
    let before = fs::read_to_string(&elsewhere).unwrap();
    let done = history.forget("odd.wav").unwrap();
    assert!(done.is_let_in && !done.is_held);
    assert_eq!(fs::read_to_string(&elsewhere).unwrap(), before);
    history.save("Goes on").unwrap();
    assert!(!ever_recorded(studio.path()).contains("odd.wav"));
}

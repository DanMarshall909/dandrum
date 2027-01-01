use std::fs;
use std::time::{Duration, Instant};

use crate::history::{History, Part};
use crate::recorder::{LARGE, Notice, Recorder};
use crate::test_folder::{TestFolder, git_command};

const PATCH: &str = "patches/bass.yaml";

fn repository() -> TestFolder {
    let studio = TestFolder::new();
    let made = git_command()
        .args(["init", "--quiet"])
        .current_dir(studio.path())
        .status();
    assert!(made.unwrap().success());
    studio
}

/// What is told first after this.
fn next_notice(recorder: &Recorder) -> Notice {
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(20) {
        if let Some(notice) = recorder.take_notices().pop() {
            return notice;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("nothing was told");
}

fn reasons(studio: &TestFolder) -> Vec<String> {
    let all = History::open(studio.path()).unwrap().snapshots().unwrap();
    all.into_iter().map(|one| one.reason).collect()
}

#[test]
fn what_is_asked_for_is_recorded_before_it_ends() {
    let studio = repository();
    let recorder = Recorder::start(studio.path());
    recorder.save("Begun");
    let notice = next_notice(&recorder);
    assert!(
        notice.text.starts_with("Saved as ") && !notice.is_shown,
        "{notice:?}"
    );
    studio.save(PATCH, "warmer");
    recorder.record();
    drop(recorder);
    assert_eq!(reasons(&studio), ["Changed patches/bass.yaml", "Opened"]);
}

#[test]
fn a_large_file_is_told_of_and_recorded() {
    let studio = repository();
    let recorder = Recorder::start(studio.path());
    recorder.save("Begun");
    next_notice(&recorder);
    let take = fs::File::create(studio.path().join("take.wav")).unwrap();
    take.set_len(LARGE).unwrap();
    recorder.record();
    recorder.save("Not larger than the size");
    assert!(next_notice(&recorder).text.starts_with("Saved as"));
    take.set_len(LARGE * 2).unwrap();
    recorder.record();
    let notice = next_notice(&recorder);
    assert!(
        notice.text.starts_with("take.wav is large, at 20 MB."),
        "{notice:?}"
    );
    assert!(notice.is_shown);
    drop(recorder);
    assert_eq!(reasons(&studio)[0], "Changed take.wav");
}

#[test]
fn an_older_version_is_told_of() {
    let studio = repository();
    let history = History::open(studio.path()).unwrap();
    let first = history.save("First").unwrap();
    studio.save(PATCH, "later");
    let second = history.save("Second").unwrap();
    history.restore(&first.name, Part::Everything).unwrap();
    let notice = next_notice(&Recorder::start(studio.path()));
    assert!(
        notice.is_shown && notice.text.contains(&second.name),
        "{notice:?}"
    );
}

#[test]
fn without_a_repository_it_says_so_and_goes_on() {
    let studio = TestFolder::new();
    let recorder = Recorder::start(studio.path());
    let notice = next_notice(&recorder);
    assert!(
        !notice.is_shown && notice.text.contains("git init"),
        "{notice:?}"
    );
    recorder.record();
    recorder.save("Mine");
    let notice = next_notice(&recorder);
    assert!(
        notice.is_shown && notice.text.starts_with("The studio was not saved."),
        "{notice:?}"
    );
}

#[test]
fn a_repository_that_breaks_is_told_of() {
    let studio = repository();
    let recorder = Recorder::start(studio.path());
    recorder.save("Begun");
    next_notice(&recorder);
    fs::remove_dir_all(studio.path().join(".git")).unwrap();
    studio.save(PATCH, "warmer");
    recorder.record();
    assert!(
        next_notice(&recorder)
            .text
            .starts_with("The change was not recorded.")
    );
    recorder.save("Mine");
    assert!(
        next_notice(&recorder)
            .text
            .starts_with("The studio was not saved.")
    );
}

#[test]
fn a_studio_that_cannot_be_recorded_as_it_opens_is_told_of() {
    let studio = repository();
    fs::create_dir(studio.path().join(".git/studio-lock")).unwrap();
    let notice = next_notice(&Recorder::start(studio.path()));
    assert!(
        notice.text.starts_with("The change was not recorded."),
        "{notice:?}"
    );
}

#[test]
fn a_repository_within_it_is_told_of_once() {
    let studio = repository();
    studio.save("songs/shared/steps.yaml", "[1]");
    let made = git_command()
        .args(["init", "--quiet", "songs/shared"])
        .current_dir(studio.path())
        .status();
    assert!(made.unwrap().success());
    let recorder = Recorder::start(studio.path());
    let notice = next_notice(&recorder);
    assert!(
        notice.is_shown && notice.text.contains("songs/shared/"),
        "{notice:?}"
    );
    recorder.record();
    recorder.save("Mine");
    let notice = next_notice(&recorder);
    assert!(notice.text.starts_with("Saved as"), "{notice:?}");
}

#[test]
fn a_file_that_holds_what_was_forgotten_is_told_of_once() {
    let studio = repository();
    studio.save(PATCH, "warm");
    let history = History::open(studio.path()).unwrap();
    history.record().unwrap();
    history.forget(PATCH).unwrap();
    fs::remove_file(studio.path().join(".gitignore")).unwrap();
    let recorder = Recorder::start(studio.path());
    let notice = next_notice(&recorder);
    assert!(notice.is_shown && notice.text.contains(PATCH), "{notice:?}");
    recorder.save("Goes on");
    assert!(next_notice(&recorder).text.starts_with("Saved as "));
    studio.save("patches/other.yaml", "new");
    recorder.save("And on");
    assert!(next_notice(&recorder).text.starts_with("Saved as "));
}

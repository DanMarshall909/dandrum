use std::fs;

use crate::command::run;
use crate::test_folder::{TestFolder, git_command};

const PATCH: &str = "patches/bass.yaml";

struct Terminal(TestFolder);

impl Terminal {
    fn new() -> Self {
        let studio = TestFolder::new();
        let made = git_command()
            .args(["init", "--quiet"])
            .current_dir(studio.path())
            .status();
        assert!(made.unwrap().success());
        Self(studio)
    }

    /// A command, with the studio's folder after its name.
    fn run(&self, words: &[&str]) -> Result<String, String> {
        let folder = self.0.path().to_str().unwrap();
        run(&[&words[..1], &[folder], &words[1..]].concat()).expect("it is a command")
    }

    fn says(&self, words: &[&str]) -> String {
        self.run(words).unwrap()
    }

    fn refuses(&self, words: &[&str]) -> String {
        self.run(words).unwrap_err()
    }

    fn patch(&self) -> String {
        fs::read_to_string(self.0.path().join(PATCH)).unwrap()
    }
}

#[test]
fn a_studio_is_saved_listed_and_brought_back() {
    let terminal = Terminal::new();
    assert_eq!(terminal.says(&["versions"]), "There are no versions yet.");
    assert_eq!(terminal.says(&["timeline"]), "Nothing is recorded yet.");
    terminal.0.save(PATCH, "one");
    let saved = terminal.says(&["save", "First try\n\nIt hums."]);
    let first = saved
        .strip_prefix("Saved as ")
        .and_then(|name| name.strip_suffix('.'))
        .unwrap();
    assert_eq!(
        terminal.says(&["changes"]).lines().count(),
        1,
        "nothing has changed"
    );
    terminal.0.save(PATCH, "two");
    let changes = terminal.says(&["changes"]);
    assert!(!changes.contains("Snapshots"), "there are none: {changes}");
    for part in [first, PATCH, "-one", "+two"] {
        assert!(changes.contains(part), "{changes}");
    }
    terminal.says(&["save"]);
    terminal.says(&["note", first, "In A."]);
    let versions = terminal.says(&["versions"]);
    for part in [
        first,
        "    First try",
        "    It hums.",
        "Note: In A.",
        "Changed patches/bass.yaml",
    ] {
        assert!(versions.contains(part), "{versions}");
    }

    let absolute = terminal.0.path().join(PATCH);
    let brought = terminal.says(&["restore", first, absolute.to_str().unwrap()]);
    assert!(brought.contains("  patches/bass.yaml"), "{brought}");
    assert_eq!(terminal.patch(), "one");
    let timeline = terminal.says(&["timeline"]);
    let before = timeline.lines().nth(1).unwrap();
    let before = before.split("  ").nth(1).unwrap();
    terminal.says(&["restore", before]);
    assert_eq!(
        terminal.patch(),
        "two",
        "a shown name is enough: {timeline}"
    );
    assert!(terminal.says(&["restore", before]).contains("already"));
    terminal.says(&["restore", first, "--instrument"]);
    assert_eq!(terminal.patch(), "one");
}

#[test]
fn a_file_is_forgotten_once_it_is_confirmed() {
    let terminal = Terminal::new();
    terminal.0.save("take.wav", "sound");
    terminal.says(&["save", "With a take"]);
    let before = terminal.says(&["timeline"]);
    assert!(
        terminal
            .refuses(&["forget", "take.wav"])
            .contains("give the path twice")
    );
    let refusal = terminal.refuses(&["forget", "take.wav", "take.wv"]);
    assert!(refusal.contains("the paths differ"), "{refusal}");
    assert_eq!(terminal.says(&["timeline"]), before, "nothing changed");
    let done = terminal.says(&["forget", "./take.wav", "./take.wav"]);
    assert!(
        done.contains("take.wav was taken out of 1 snapshot and 1 version.")
            && done.contains(".gitignore"),
        "{done}"
    );
    assert!(!done.contains("STILL IN GIT"), "{done}");
}

#[test]
fn what_the_branch_holds_is_told() {
    let terminal = Terminal::new();
    terminal.0.save("take.wav", "sound");
    for words in [
        &["add", "--all"][..],
        &[
            "-c",
            "user.name=Me",
            "-c",
            "user.email=me@example.com",
            "commit",
            "--quiet",
            "--message=Mine",
        ],
    ] {
        let done = git_command()
            .args(words)
            .current_dir(terminal.0.path())
            .status();
        assert!(done.unwrap().success());
    }
    terminal.says(&["save", "With a take"]);
    fs::remove_file(terminal.0.path().join("take.wav")).unwrap();
    let done = terminal.says(&["forget", "take.wav", "take.wav"]);
    assert!(
        done.contains("STILL IN GIT") && !done.contains(".gitignore"),
        "{done}"
    );
}

#[test]
fn a_path_is_within_the_studio() {
    let terminal = Terminal::new();
    terminal.says(&["save", "One"]);
    for path in ["../other", "/etc/passwd", "", "."] {
        let refusal = terminal.refuses(&["forget", path, path]);
        assert!(refusal.contains("within the studio"), "{path:?}: {refusal}");
    }
}

#[test]
fn other_words_are_no_command() {
    for words in [
        &[][..],
        &["save"],
        &["render", "x"],
        &["restore", "x"],
        &["note", "x", "y"],
    ] {
        assert!(run(words).is_none(), "{words:?}");
    }
    let refusal = run(&["versions", "/nowhere"]).unwrap().unwrap_err();
    assert!(refusal.contains("folder"), "{refusal}");
}

#[test]
fn changes_are_since_the_beginning_without_a_version() {
    let terminal = Terminal::new();
    let history = crate::history::History::open(terminal.0.path()).unwrap();
    history.begin().unwrap();
    assert!(
        terminal
            .refuses(&["note", "lost", "?"])
            .contains("The versions are: none.")
    );
    terminal.0.save(PATCH, "one");
    history.record().unwrap();
    let changes = terminal.says(&["changes"]);
    assert!(changes.starts_with("Since the first snapshot"), "{changes}");
    assert!(changes.contains("  Changed patches/bass.yaml"), "{changes}");
}

#[test]
fn a_folder_that_is_no_studio_is_left_alone() {
    let terminal = Terminal::new();
    fs::remove_file(terminal.0.path().join("studio.yaml")).unwrap();
    for words in [
        &["save"][..],
        &["versions"],
        &["forget", "a", "a"],
        &["restore", "a"],
    ] {
        let refusal = terminal.refuses(words);
        assert!(refusal.contains("no studio.yaml"), "{refusal}");
    }
}

#[test]
fn a_repository_within_it_is_told_of() {
    let terminal = Terminal::new();
    terminal.0.save("songs/shared/steps.yaml", "[1]");
    let made = git_command()
        .args(["init", "--quiet", "songs/shared"])
        .current_dir(terminal.0.path())
        .status();
    assert!(made.unwrap().success());
    let said = terminal.says(&["save"]);
    assert!(
        said.contains("songs/shared/ is a git repository of its own"),
        "{said}"
    );
}

#[test]
fn what_becomes_of_a_forgotten_file_that_is_still_there_is_told() {
    let terminal = Terminal::new();
    terminal.0.save(".gitignore", "log/\n");
    terminal.0.save("take.wav", "a take");
    terminal.says(&["save", "With a take"]);
    let done = terminal.says(&["forget", "take.wav", "take.wav"]);
    assert!(
        done.contains("not recorded as it is now, but is once it changes"),
        "{done}"
    );
    let rules = std::fs::read_to_string(terminal.0.path().join(".gitignore"));
    assert_eq!(rules.unwrap(), "log/\n", "the rules are the musician's");
}

#[test]
fn what_is_left_out_as_it_was_forgotten_is_told() {
    let terminal = Terminal::new();
    let files = ["a.wav", "b.wav", "c.wav", "d.wav"].map(|name| format!("kit/{name}"));
    for file in &files {
        terminal.0.save(file, file);
    }
    terminal.says(&["save", "With a kit"]);
    terminal.says(&["forget", "kit", "kit"]);
    for words in [&["save"][..], &["changes"]] {
        let said = terminal.says(words);
        let named = "under its name: kit/a.wav, kit/b.wav, kit/c.wav and 1 other file. It is recorded once it changes, unless .gitignore names it.";
        assert!(said.contains(named), "{said}");
    }
}

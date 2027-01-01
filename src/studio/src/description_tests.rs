use crate::test_folder::TestFolder;
use crate::{Description, FILE, Track, Window};

/// What is said when one piece of the file is another.
fn refusal(from: &str, to: &str) -> String {
    let folder = TestFolder::new();
    folder.change(from, to);
    Description::read(folder.path()).expect_err("it is refused")
}

fn assert_says(message: &str, parts: &[&str]) {
    for part in parts {
        assert!(message.contains(part), "{message:?} says {part:?}");
    }
}

#[test]
fn a_studio_is_read_from_its_file() {
    let folder = TestFolder::new();
    let track = |name: &str, patch: &str, level| Track {
        name: name.into(),
        patch: patch.into(),
        level,
    };
    assert_eq!(
        Description::read(folder.path()),
        Ok(Description {
            studio: 1,
            title: "Night bus".into(),
            script: "script/main.ts".into(),
            live: Some("bass".into()),
            tracks: vec![
                track("bass", "patches/bass.yaml", 1.0),
                track("drums", "patches/drums.yaml", 0.5),
            ],
            windows: vec![Window {
                page: "steps".into(),
                title: "Steps".into(),
            }],
            bindings: vec![],
        })
    );
}

#[test]
fn a_studio_needs_no_window_and_no_live_track() {
    let folder = TestFolder::new();
    folder.save(
        FILE,
        "studio: 1\ntitle: Bare\nscript: script/main.ts\ntracks: []\n",
    );
    let bare = Description::read(folder.path()).unwrap();
    assert_eq!((bare.windows, bare.live), (vec![], None));
}

#[test]
fn a_file_that_is_not_there_is_named() {
    assert_says(
        &refusal("patches/bass.yaml", "patches/base.yaml"),
        &[
            "studio.yaml",
            "track \"bass\"",
            "patches/base.yaml",
            "not there",
        ],
    );
    assert_says(
        &refusal("script/main.ts", "script/mian.ts"),
        &["script", "script/mian.ts", "not there"],
    );
    assert_says(
        &refusal("page: steps", "page: mixer"),
        &["window \"Steps\"", "pages/mixer/main.tsx", "not there"],
    );
}

#[test]
fn a_folder_is_no_patch() {
    assert_says(
        &refusal("patches/bass.yaml", "patches"),
        &["track \"bass\"", "patches", "not a file"],
    );
}

#[test]
fn an_unknown_key_is_named_with_those_there_are() {
    assert_says(
        &refusal("tracks:", "trakcs:"),
        &["studio.yaml", "`trakcs`", "`tracks`", "`windows`", "line"],
    );
    assert_says(
        &refusal("level: 0.5", "volume: 0.5"),
        &["`volume`", "`name`", "`patch`", "`level`"],
    );
}

#[test]
fn two_tracks_of_one_name_are_refused() {
    assert_says(
        &refusal("name: drums", "name: bass"),
        &["two tracks", "\"bass\"", "its own name"],
    );
}

#[test]
fn a_track_has_a_name_and_a_level_from_0_to_1() {
    assert_says(&refusal("name: drums", "name: ''"), &["track 2", "name"]);
    for level in ["-0.1", "1.1", ".nan"] {
        assert_says(
            &refusal("level: 0.5", &format!("level: {level}")),
            &["track \"drums\"", "level", "from 0 to 1"],
        );
    }
    for level in ["0", "1"] {
        let folder = TestFolder::new();
        folder.change("level: 0.5", &format!("level: {level}"));
        assert!(Description::read(folder.path()).is_ok());
    }
}

#[test]
fn a_live_track_is_one_there_is() {
    assert_says(
        &refusal("live: bass", "live: base"),
        &["live", "\"base\"", "bass, drums"],
    );
}

#[test]
fn a_studio_from_a_later_host_is_refused_by_its_version_alone() {
    let folder = TestFolder::new();
    folder.save(FILE, "studio: 2\nsomething_new: true\n");
    let message = Description::read(folder.path()).unwrap_err();
    assert_says(&message, &["version 2", "version 1", "newer Dandrum"]);
}

#[test]
fn a_studio_says_its_version() {
    for text in ["title: Night bus\n", "studio: one\n", "studio: 0\n", ""] {
        let folder = TestFolder::new();
        folder.save(FILE, text);
        let message = Description::read(folder.path()).unwrap_err();
        assert_says(&message, &["studio.yaml", "`studio: 1`"]);
    }
}

#[test]
fn yaml_that_cannot_be_read_says_where() {
    assert_says(
        &refusal("title: Night bus", "title: [Night"),
        &["studio.yaml", "line"],
    );
}

#[test]
fn a_folder_with_no_studio_says_what_is_missing() {
    let folder = TestFolder::new();
    std::fs::remove_file(folder.path().join(FILE)).unwrap();
    let message = Description::read(folder.path()).unwrap_err();
    let path = folder.path().display().to_string();
    assert_says(&message, &[&path, "studio.yaml", "not a studio"]);
}

#[test]
fn a_path_out_of_the_studio_is_refused() {
    for path in ["../bass.yaml", "patches/../../bass.yaml", "/etc/hostname"] {
        assert_says(
            &refusal("patches/bass.yaml", path),
            &["track \"bass\"", path, "inside the studio"],
        );
    }
    assert_says(
        &refusal("page: steps", "page: ../steps"),
        &["window \"Steps\"", "../steps", "inside the studio"],
    );
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_studio_is_refused() {
    let outside = TestFolder::new();
    let folder = TestFolder::new();
    let link = folder.path().join("patches/link.yaml");
    std::os::unix::fs::symlink(outside.path().join("patches/bass.yaml"), link).unwrap();
    folder.change("patches/bass.yaml", "patches/link.yaml");
    let message = Description::read(folder.path()).unwrap_err();
    assert_says(&message, &["patches/link.yaml", "inside the studio"]);
}

#[test]
fn a_binding_that_cannot_work_is_named_by_its_place() {
    let folder = TestFolder::new();
    let good = "{ from: { note: 36 }, to: { mute: drums } }";
    folder.bind(good);
    assert_eq!(Description::read(folder.path()).unwrap().bindings.len(), 1);
    let refusal = |second: &str| {
        folder.bind(&format!("{good}\n  - {second}"));
        Description::read(folder.path()).unwrap_err()
    };
    assert_says(
        &refusal("{ from: { control: 1 }, through: wobble, to: tempo }"),
        &[
            "studio.yaml",
            "binding 2 goes through",
            "wobble",
            "toggle, hold",
        ],
    );
    assert_says(
        &refusal("{ from: { control: 1 }, to: { level: lead } }"),
        &[
            "binding 2 is to the track \"lead\"",
            "The tracks are: bass, drums",
        ],
    );
}

#[test]
fn a_script_that_shapes_is_a_file_in_the_studio() {
    let folder = TestFolder::new();
    let bind = |file: &str| {
        folder.bind(&format!(
            "{{ from: {{ control: 1 }}, through: {{ script: {file} }}, to: {{ value: a }} }}"
        ));
        Description::read(folder.path())
    };
    let refused = |file| bind(file).unwrap_err();
    assert_says(
        &refused("shapes/square.rhai"),
        &["the script of binding 1", "shapes/square.rhai", "not there"],
    );
    assert_says(
        &refused("../square.rhai"),
        &["../square.rhai", "inside the studio"],
    );
    folder.save("shapes/square.rhai", "");
    assert!(bind("shapes/square.rhai").is_ok());
}

#[test]
fn a_folder_that_no_page_loads_from_is_refused() {
    let folder = TestFolder::new();
    for name in ["C# jams", "who?"] {
        folder.save(&format!("{name}/{FILE}"), "studio: 1");
        let refusal = Description::read(&folder.path().join(name)).unwrap_err();
        assert_says(&refusal, &[name, "Rename or move"]);
    }
}

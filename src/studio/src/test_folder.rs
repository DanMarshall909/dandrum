use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::{env, fs, process};

use crate::FILE;

/// A studio with two tracks and a window, in a folder that goes when this does.
pub struct TestFolder(PathBuf);

pub const YAML: &str = "\
studio: 1
title: Night bus
script: script/main.ts
live: bass
tracks:
  - name: bass
    patch: patches/bass.yaml
  - name: drums
    patch: patches/drums.yaml
    level: 0.5
windows:
  - page: steps
    title: Steps
";

impl TestFolder {
    pub fn new() -> Self {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "dandrum-studio-{}-{}",
            process::id(),
            MADE.fetch_add(1, Relaxed)
        );
        let folder = Self(env::temp_dir().join(name));
        for file in [
            "patches/bass.yaml",
            "patches/drums.yaml",
            "script/main.ts",
            "pages/steps/main.tsx",
        ] {
            folder.save(file, "");
        }
        folder.save(FILE, YAML);
        folder
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn save(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Saves `studio.yaml` as it was with one piece of text in place of another.
    pub fn change(&self, from: &str, to: &str) {
        assert!(YAML.contains(from), "{from} is in the file");
        self.save(FILE, &YAML.replacen(from, to, 1));
    }

    /// Saves `studio.yaml` with one binding.
    pub fn bind(&self, binding: &str) {
        self.save(FILE, &format!("{YAML}bindings:\n  - {binding}\n"));
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn git_command() -> process::Command {
    command_of("git")
}

/// A program as a person runs it, and not as a hook of Dandrum's own repository does, which tells the
/// programs that it runs of that repository.
pub(crate) fn command_of(program: &str) -> process::Command {
    let mut command = process::Command::new(program);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
}

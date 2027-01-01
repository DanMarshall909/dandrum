use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path};

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::binding::{Binding, Shaping};

/// The file that makes a folder a studio.
pub const FILE: &str = "studio.yaml";
/// The version of that file this host reads.
pub const VERSION: u32 = 1;

/// Letters that end the path in a page's address, whatever is done to write them.
const NOT_IN_A_PATH: [char; 2] = ['#', '?'];

/// A studio as its `studio.yaml` describes it. Paths are within its folder.
#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    pub studio: u32,
    pub title: String,
    pub script: String,
    /// The track that keys play.
    pub live: Option<String>,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub windows: Vec<Window>,
    #[serde(default, deserialize_with = "read_bindings")]
    pub bindings: Vec<Binding>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub patch: String,
    #[serde(default = "full_level")]
    pub level: f32,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    /// The name of a folder in `pages`.
    pub page: String,
    pub title: String,
}

/// The version alone, which is read first: a later one may have keys unknown here.
#[derive(Deserialize)]
struct Versioned {
    studio: u32,
}

fn full_level() -> f32 {
    1.0
}

/// Names the binding that is refused by its place in the list.
fn read_bindings<'a, D: Deserializer<'a>>(from: D) -> Result<Vec<Binding>, D::Error> {
    let written = Vec::<serde_yaml::Value>::deserialize(from)?;
    let read = |(index, binding)| {
        Binding::read(binding)
            .map_err(|reason| D::Error::custom(format!("binding {} {reason}", index + 1)))
    };
    written.iter().enumerate().map(read).collect()
}

/// Where the source of a window's page is.
pub fn page_file(page: &str) -> String {
    format!("pages/{page}/main.tsx")
}

impl Description {
    /// Reads and checks the studio in a folder. A refusal says what is wrong and what
    /// would be accepted.
    pub fn read(folder: &Path) -> Result<Self, String> {
        let path = folder.display().to_string();
        if let Some(letter) = path.chars().find(|letter| NOT_IN_A_PATH.contains(letter)) {
            return Err(format!(
                "{path} has a {letter} in it, and a web view cannot load pages from there. Rename or move the folder."
            ));
        }
        let text = fs::read_to_string(folder.join(FILE)).map_err(|error| {
            let folder = folder.display();
            format!("{folder} is not a studio: its {FILE} cannot be read ({error}).")
        })?;
        Self::parse(&text)
            .and_then(|studio| studio.check(folder).map(|()| studio))
            .map_err(|reason| format!("{FILE}: {reason}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        // Text that is no YAML at all is told apart from a version that is missing.
        serde_yaml::from_str::<serde_yaml::Value>(text).map_err(|error| error.to_string())?;
        match serde_yaml::from_str(text) {
            Ok(Versioned { studio: VERSION }) => {
                serde_yaml::from_str(text).map_err(|error| error.to_string())
            }
            Ok(Versioned { studio }) if studio > VERSION => Err(format!(
                "this studio is version {studio} and this host reads version {VERSION}. \
                 Open it with a newer Dandrum."
            )),
            _ => Err(format!("give the version as `studio: {VERSION}`.")),
        }
    }

    fn check(&self, folder: &Path) -> Result<(), String> {
        check_file(folder, &self.script).map_err(|reason| format!("the script {reason}"))?;
        let mut names = HashSet::new();
        for (index, track) in self.tracks.iter().enumerate() {
            let name = &track.name;
            if name.is_empty() {
                return Err(format!("track {} needs a name.", index + 1));
            }
            if !names.insert(name) {
                return Err(format!(
                    "two tracks are called {name:?}. Give each its own name."
                ));
            }
            if !(0.0..=1.0).contains(&track.level) {
                return Err(format!(
                    "track {name:?} has the level {}. A level is from 0 to 1.",
                    track.level
                ));
            }
            check_file(folder, &track.patch)
                .map_err(|reason| format!("the patch of track {name:?} {reason}"))?;
        }
        if let Some(live) = self.live.as_ref().filter(|live| !names.contains(live)) {
            let tracks: Vec<_> = self.tracks.iter().map(|track| &*track.name).collect();
            return Err(format!(
                "live names the track {live:?}, which there is not. The tracks are: {}.",
                tracks.join(", ")
            ));
        }
        for (index, binding) in self.bindings.iter().enumerate() {
            if let Some(track) = binding
                .target
                .track()
                .filter(|track| !self.tracks.iter().any(|known| known.name == *track))
            {
                let tracks: Vec<_> = self.tracks.iter().map(|track| &*track.name).collect();
                return Err(format!(
                    "binding {} is to the track {track:?}, which there is not. The tracks are: {}.",
                    index + 1,
                    tracks.join(", ")
                ));
            }
        }
        for (index, binding) in self.bindings.iter().enumerate() {
            for part in &binding.through {
                if let Shaping::Script(file) = part {
                    check_file(folder, file).map_err(|reason| {
                        format!("the script of binding {} {reason}", index + 1)
                    })?;
                }
            }
        }
        for window in &self.windows {
            check_file(folder, &page_file(&window.page))
                .map_err(|reason| format!("the page of window {:?} {reason}", window.title))?;
        }
        Ok(())
    }
}

/// Says what is wrong with a path that is to be a file in the studio.
fn check_file(folder: &Path, file: &str) -> Result<(), String> {
    let outside = || format!("is {file}. It must be a path inside the studio.");
    let is_plain = |part| matches!(part, Component::Normal(_));
    if !Path::new(file).components().all(is_plain) {
        return Err(outside());
    }
    let path = folder.join(file);
    let (Ok(real), Ok(root)) = (path.canonicalize(), folder.canonicalize()) else {
        return Err(format!("is {file}, which is not there."));
    };
    // A link may lead out of it.
    if !real.starts_with(root) {
        return Err(outside());
    }
    if !real.is_file() {
        return Err(format!("is {file}, which is not a file."));
    }
    Ok(())
}

//! Records an open studio on a thread of its own, one thing after another, so that nothing
//! that plays or listens waits for git.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use serde::Serialize;

use crate::command::{not_held, same_as_forgotten};
use crate::history::{History, Snapshot};

/// From how many bytes on a file is told of, as git keeps every version of it whole.
pub const LARGE: u64 = 10_000_000;
const MEGABYTE: f64 = 1e6;

/// Something for the musician to know.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notice {
    pub text: String,
    /// Whether a window shows it, and not the log alone.
    #[serde(rename = "isShown")]
    pub is_shown: bool,
}

enum Task {
    Record,
    Save(String),
}

pub struct Recorder {
    tasks: Option<Sender<Task>>,
    notices: Arc<Mutex<Vec<Notice>>>,
    thread: Option<JoinHandle<()>>,
}

impl Recorder {
    /// Records the studio as it is opened.
    pub fn start(folder: &Path) -> Self {
        let (tasks, asked) = channel();
        let notices = Arc::new(Mutex::new(Vec::new()));
        let worker = Worker {
            folder: folder.to_owned(),
            notices: notices.clone(),
        };
        Self {
            tasks: Some(tasks),
            notices,
            thread: Some(thread::spawn(move || worker.run(&asked))),
        }
    }

    /// Records what was applied, without waiting.
    pub fn record(&self) {
        self.ask(Task::Record);
    }

    /// Makes a version, without waiting. A notice says which, or why not.
    pub fn save(&self, message: &str) {
        self.ask(Task::Save(message.to_owned()));
    }

    fn ask(&self, task: Task) {
        // The thread listens until this is dropped.
        let _ = self.tasks.as_ref().map(|tasks| tasks.send(task));
    }

    /// What there is to know since the last call.
    pub fn take_notices(&self) -> Vec<Notice> {
        std::mem::take(&mut lock(&self.notices))
    }
}

impl Drop for Recorder {
    /// Waits until all that was asked for is recorded.
    fn drop(&mut self) {
        self.tasks = None;
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

fn lock(notices: &Mutex<Vec<Notice>>) -> MutexGuard<'_, Vec<Notice>> {
    notices.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Worker {
    folder: PathBuf,
    notices: Arc<Mutex<Vec<Notice>>>,
}

impl Worker {
    fn tell(&self, text: String, is_shown: bool) {
        lock(&self.notices).push(Notice { text, is_shown });
    }

    fn run(&self, asked: &Receiver<Task>) {
        let history = match History::open(&self.folder) {
            Ok(history) => history,
            Err(reason) => {
                self.tell(reason.clone(), false);
                for task in asked {
                    if matches!(task, Task::Save(_)) {
                        self.tell(format!("The studio was not saved. {reason}"), true);
                    }
                }
                return;
            }
        };
        match history.begin() {
            Ok(opened) => {
                self.warn_of_large_files(&history, opened.recorded);
                if let Some(newer) = opened.newer {
                    let text = format!(
                        "There is a newer version of this studio, {} ({}). The files are those of an older one and were left \
                         as they are. To have the newer one: dandrum-studio restore <folder> {}",
                        newer.name, newer.message, newer.name
                    );
                    self.tell(text, true);
                }
            }
            Err(reason) => self.was_not_recorded(&reason),
        }
        let mut told = HashSet::new();
        self.warn_of_what_is_left_out(&history, &mut told);
        for task in asked {
            match task {
                Task::Record => match history.record() {
                    Ok(recorded) => self.warn_of_large_files(&history, recorded),
                    Err(reason) => self.was_not_recorded(&reason),
                },
                Task::Save(message) => match history.save(&message) {
                    Ok(version) => self.tell(format!("Saved as {}.", version.name), false),
                    Err(reason) => self.tell(format!("The studio was not saved. {reason}"), true),
                },
            }
            self.warn_of_what_is_left_out(&history, &mut told);
        }
        history.tidy();
    }

    fn was_not_recorded(&self, reason: &str) {
        self.tell(format!("The change was not recorded. {reason}"), true);
    }

    /// Once for each.
    fn warn_of_what_is_left_out(&self, history: &History, told: &mut HashSet<String>) {
        for folder in history.repositories_within().unwrap_or_default() {
            let text = not_held(&folder);
            if told.insert(folder) {
                self.tell(text, true);
            }
        }
        let mut left_out = history.left_out().unwrap_or_default();
        left_out.retain(|file| told.insert(file.clone()));
        if let Some(text) = same_as_forgotten(&left_out) {
            self.tell(text, true);
        }
    }

    fn warn_of_large_files(&self, history: &History, recorded: Option<Snapshot>) {
        let sizes = recorded.map(|_| history.sizes_of_newest().unwrap_or_default());
        for (file, bytes) in sizes.unwrap_or_default() {
            if bytes > LARGE {
                let text = format!(
                    "{file} is large, at {:.0} MB. Each version of it stays in the studio's history for good. To keep it out, \
                     name it in .gitignore; to take it out again, use dandrum-studio forget.",
                    bytes as f64 / MEGABYTE
                );
                self.tell(text, true);
            }
        }
    }
}

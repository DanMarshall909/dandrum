//! A program that runs beside the host and is talked to in lines of text.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The most lines that wait for a program that is slow to read them.
const WAITING_LINES: usize = 4096;
/// How long a program has to finish once its input has ended.
const FINISH: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_millis(5);

/// Lets this program live on when one that it writes to ends. Rust sees to that where `main` is its own, and the
/// host's is not.
pub(crate) fn outlive_others() {
    #[cfg(unix)]
    {
        const SIGPIPE: i32 = 13;
        const SIG_IGN: usize = 1;
        unsafe extern "C" {
            fn signal(number: i32, handler: usize) -> usize;
        }
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            unsafe { signal(SIGPIPE, SIG_IGN) };
        });
    }
}

/// Dropping it ends the program's input, and then the program if it does not finish.
pub struct Process {
    child: Child,
    lines: Option<SyncSender<String>>,
    reader: Option<JoinHandle<()>>,
}

impl Process {
    /// Starts a program. `hear` is given each line it prints, and then `None` once, on
    /// a thread of its own. What it writes to its error output goes to the host's.
    pub fn start(
        program: &str,
        arguments: &[&str],
        mut hear: impl FnMut(Option<&str>) + Send + 'static,
    ) -> Result<Self, String> {
        outlive_others();
        let mut child = Command::new(program)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{program} cannot be started: {error}."))?;
        let mut input = child.stdin.take().expect("its input was asked for");
        let output = child.stdout.take().expect("its output was asked for");

        let (lines, waiting) = sync_channel::<String>(WAITING_LINES);
        // Not joined: it may be held up by a program that does not read, and ends with it.
        thread::spawn(move || {
            for line in waiting {
                if writeln!(input, "{line}").is_err() {
                    return;
                }
            }
        });
        let reader = thread::spawn(move || {
            for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
                hear(Some(&String::from_utf8_lossy(&line)));
            }
            hear(None);
        });
        Ok(Self {
            child,
            lines: Some(lines),
            reader: Some(reader),
        })
    }

    /// Hands over a line, without waiting. False if the program has ended or is far
    /// behind in reading.
    pub fn send(&self, line: &str) -> bool {
        self.lines
            .as_ref()
            .is_some_and(|lines| lines.try_send(line.to_owned()).is_ok())
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.lines = None;
        let deadline = Instant::now() + FINISH;
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < deadline {
            thread::sleep(LOOK);
        }
        // Neither does anything to a program that has finished.
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = self.reader.take().map(JoinHandle::join);
    }
}

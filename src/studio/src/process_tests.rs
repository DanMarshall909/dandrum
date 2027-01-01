use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use crate::process::Process;

const PATIENCE: Duration = Duration::from_secs(10);

/// Runs a shell script, as a program there is on every machine this is tested on.
fn shell(script: &str) -> (Process, Receiver<Option<String>>) {
    let (sender, heard) = channel();
    let process = Process::start("sh", &["-c", script], move |line| {
        let _ = sender.send(line.map(str::to_owned));
    });
    (process.unwrap(), heard)
}

fn next(heard: &Receiver<Option<String>>) -> Option<String> {
    heard.recv_timeout(PATIENCE).expect("something is heard")
}

#[test]
fn a_line_goes_in_and_a_line_comes_out() {
    let (process, heard) = shell("while read line; do echo \"got $line\"; done");
    assert!(process.send("one"));
    assert!(process.send("two"));
    assert_eq!(next(&heard).as_deref(), Some("got one"));
    assert_eq!(next(&heard).as_deref(), Some("got two"));
}

#[test]
fn a_program_that_ends_says_so_once() {
    let (process, heard) = shell("echo last");
    assert_eq!(next(&heard).as_deref(), Some("last"));
    assert_eq!(next(&heard), None);
    drop(process);
    assert!(heard.try_recv().is_err());
}

#[test]
fn a_program_that_is_not_there_is_named() {
    let refusal = Process::start("dandrum-no-such-program", &[], |_| {});
    let message = refusal.err().unwrap();
    assert!(message.contains("dandrum-no-such-program"), "{message}");
}

#[test]
fn dropping_it_lets_the_program_finish() {
    let (process, heard) = shell("while read line; do :; done; echo bye");
    drop(process);
    assert_eq!(next(&heard).as_deref(), Some("bye"));
}

#[test]
fn a_program_that_does_not_finish_is_ended() {
    // `exec` leaves one process, as Node is.
    let (process, _heard) = shell("exec sleep 60");
    let started = Instant::now();
    drop(process);
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn a_program_that_does_not_read_never_makes_the_sender_wait() {
    let (process, _heard) = shell("exec sleep 60");
    let line = "x".repeat(1000);
    let started = Instant::now();
    let taken = (0..100_000).take_while(|_| process.send(&line)).count();
    assert!(taken < 100_000, "it is refused in the end");
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn text_that_is_not_utf_8_does_not_stop_the_lines() {
    let (_process, heard) = shell("printf '\\377\\n'; echo after");
    assert_eq!(next(&heard).as_deref(), Some("\u{fffd}"));
    assert_eq!(next(&heard).as_deref(), Some("after"));
}

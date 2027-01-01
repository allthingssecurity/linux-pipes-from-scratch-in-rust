//! Chapter 1: the same pipeline with Rust's standard library, two ways.
use std::process::{Command, Stdio};

/// What wc printed, without the spaces some versions of wc put in front.
fn trimmed(output: &[u8]) -> String {
    String::from_utf8_lossy(output).trim().to_string()
}

/// With Stdio::piped(): Rust makes the pipe while it starts seq, and
/// seq's standard output becomes wc's standard input.
fn with_piped() {
    println!("-- Command and Stdio::piped(): seq 100000 | wc -l");
    let mut seq = Command::new("seq").arg("100000").stdout(Stdio::piped()).spawn().expect("seq starts");
    let read_end = seq.stdout.take().expect("the pipe's read end");
    let wc = Command::new("wc").arg("-l").stdin(read_end).output().expect("wc runs");
    seq.wait().expect("seq ends");
    println!("wc printed: {}", trimmed(&wc.stdout));
}

/// With std::io::pipe(): make the pipe first, then hand one end to each
/// program.
fn with_io_pipe() {
    println!("-- std::io::pipe(): seq 100000 | wc -l");
    let (read_end, write_end) = std::io::pipe().expect("a pipe");
    let mut seq = Command::new("seq").arg("100000").stdout(write_end).spawn().expect("seq starts");
    let wc = Command::new("wc").arg("-l").stdin(read_end).output().expect("wc runs");
    seq.wait().expect("seq ends");
    println!("wc printed: {}", trimmed(&wc.stdout));
}

/// `conduit command`.
pub fn command() {
    with_piped();
    with_io_pipe();
}

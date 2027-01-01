//! Chapter 2: end of file. A read returns 0 bytes only when the pipe is
//! empty and every write end is shut, in every process that had one.
use crate::sys::{_exit, close_fd, fork, new_pipe, read_fd, wait_for, write_fd};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread;
use std::time::Duration;

/// Start a child process that writes `lines` into the pipe and exits.
/// Returns the child's process number.
fn child_writes(read_end: i32, write_end: i32, lines: &[&[u8]]) -> i32 {
    // UNSAFE: the child only closes, writes and exits.
    let pid = unsafe { fork() };
    if pid == 0 {
        close_fd(read_end);
        for line in lines {
            let _ = write_fd(write_end, line);
        }
        // UNSAFE: end the child here, without running the parent's code.
        unsafe { _exit(0) };
    }
    pid
}

/// Read once and say what came.
fn read_once(read_end: i32) -> usize {
    let mut buffer = [0u8; 100];
    let n = read_fd(read_end, &mut buffer).expect("read");
    let text = String::from_utf8_lossy(&buffer[..n]);
    if n == 0 {
        println!("  read returned 0 bytes: end of file");
    } else {
        println!("  read returned {n} bytes: {text:?}");
    }
    n
}

/// The parent shuts its write end, then reads until end of file.
fn closed_properly() {
    println!("A child writes \"hello\\n\" and \"bye\\n\" into a pipe, then exits.");
    println!("The parent shuts its own write end, waits for the child, and reads:");
    let (read_end, write_end) = new_pipe();
    let child = child_writes(read_end, write_end, &[b"hello\n", b"bye\n"]);
    close_fd(write_end);
    println!("  child: {}", wait_for(child));
    while read_once(read_end) > 0 {}
    close_fd(read_end);
}

/// The parent forgets to shut its write end: the second read never ends,
/// until the parent shuts it.
fn left_open() {
    println!("The same, but the parent keeps its write end open:");
    let (read_end, write_end) = new_pipe();
    let child = child_writes(read_end, write_end, &[b"hello\n"]);
    println!("  child: {}", wait_for(child));
    read_once(read_end);
    // Read again in a thread, and see whether that read returns.
    let returned = Arc::new(AtomicBool::new(false));
    let flag = returned.clone();
    let reader = thread::spawn(move || {
        read_once(read_end);
        flag.store(true, SeqCst);
    });
    thread::sleep(Duration::from_secs(1));
    println!(
        "  a second read, after 1 s: returned: {}",
        if returned.load(SeqCst) { "yes" } else { "no, it waits" }
    );
    println!("  the parent shuts its write end:");
    close_fd(write_end);
    reader.join().expect("the reader thread");
    close_fd(read_end);
}

/// `conduit eof`.
pub fn eof() {
    closed_properly();
    println!();
    left_open();
}

/// `conduit hang`: seq 100000 | wc -l with std::io::pipe(), but the
/// Command that started seq is kept in a variable. It still holds the
/// pipe's write end, so wc never sees end of file, until the Command goes.
pub fn hang() {
    println!("seq 100000 | wc -l, with std::io::pipe(); the Command for seq is kept");
    println!("in a variable, `seq`:");
    let (read_end, write_end) = std::io::pipe().expect("a pipe");
    let mut seq = Command::new("seq");
    seq.arg("100000").stdout(write_end);
    let mut seq_process = seq.spawn().expect("seq starts");
    let mut wc =
        Command::new("wc").arg("-l").stdin(read_end).stdout(Stdio::piped()).spawn().expect("wc starts");
    seq_process.wait().expect("seq ends");
    println!("  seq has finished");
    thread::sleep(Duration::from_secs(1));
    let done = wc.try_wait().expect("ask about wc").is_some();
    println!("  wc, 1 s later: {}", if done { "finished" } else { "still waits: no end of file" });
    drop(seq);
    println!("  drop(seq): the Command, and its write end, are gone");
    let out = wc.wait_with_output().expect("wc ends");
    println!("  wc printed: {}", String::from_utf8_lossy(&out.stdout).trim());
}

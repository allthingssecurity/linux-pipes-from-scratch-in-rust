//! Chapter 6 (Linux): a pipe's size can be changed with fcntl
//! F_SETPIPE_SZ. The kernel rounds the size up to a power-of-two number of
//! pages, and an ordinary user may not go above /proc/sys/fs/pipe-max-size.
use crate::commas;
use crate::sys::{close_fd, new_pipe, pipe_size, set_nonblocking, set_pipe_size, write_fd};
use std::io::{Error, ErrorKind};

/// An error with its C name, for the errors this program expects.
fn named(e: &Error) -> String {
    let name = match e.raw_os_error() {
        Some(1) => " (EPERM)",
        Some(16) => " (EBUSY)",
        _ => "",
    };
    // The error's own words, without the "(os error N)" at their end.
    let text = e.to_string();
    let words = text.split(" (os error").next().unwrap_or("");
    format!("refused: {words}{name}")
}

/// Ask for a size, and say what the pipe got.
fn ask(write_end: i32, bytes: usize) {
    let answer = match set_pipe_size(write_end, bytes) {
        Ok(got) => format!("got {}", commas(got)),
        Err(e) => named(&e),
    };
    println!("  ask for {:>9} bytes: {answer}", commas(bytes));
}

/// `conduit resize`.
pub fn resize() {
    let limit = std::fs::read_to_string("/proc/sys/fs/pipe-max-size").unwrap_or_default();
    let limit: usize = limit.trim().parse().unwrap_or(0);
    let (read_end, write_end) = new_pipe();
    println!("A new pipe: {} bytes (F_GETPIPE_SZ).", commas(pipe_size(write_end)));
    println!("The largest size you may ask for (/proc/sys/fs/pipe-max-size): {}", commas(limit));
    println!("F_SETPIPE_SZ on the same pipe, one size after another:");
    for bytes in [100, 10_000, 1 << 20, 2 << 20] {
        ask(write_end, bytes);
    }
    // Fill the 1 MiB pipe, then ask for a size smaller than what it holds.
    set_nonblocking(write_end);
    let mut held = 0;
    loop {
        match write_fd(write_end, &[b'x'; 4096]) {
            Ok(n) => held += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => crate::fail(&format!("write: {e}")),
        }
    }
    println!(
        "The pipe is now {} bytes; 4,096-byte writes put {} bytes in it.",
        commas(pipe_size(write_end)),
        commas(held)
    );
    println!("Shrink the full pipe:");
    ask(write_end, 4096);
    close_fd(read_end);
    close_fd(write_end);
}

//! Chapter 3: writing into a pipe that nobody reads any more. The kernel
//! sends the writer the signal SIGPIPE, which ends it (exit code 141 in
//! the shell: 128 + 13). A Rust program ignores SIGPIPE, so its write
//! fails with the error EPIPE instead, and println! panics.
use crate::sys::{
    _exit, SIG_DFL, SIG_IGN, SIGPIPE, close_fd, fork, new_pipe, set_signal, wait_for, write_fd,
};
use std::io::{ErrorKind, Write};

/// What SIGPIPE is set to in this process, in words.
fn sigpipe_now() -> &'static str {
    // There is no call that only reads the setting: set it, and put the
    // old one back.
    let before = set_signal(SIGPIPE, SIG_IGN);
    set_signal(SIGPIPE, before);
    match before {
        SIG_IGN => "ignored",
        SIG_DFL => "the default (end the process)",
        _ => "a function of the program's own",
    }
}

/// `conduit sigpipe`.
pub fn sigpipe() {
    println!("SIGPIPE in this Rust program, when main starts: {}", sigpipe_now());
    // A pipe whose read end is already shut: nobody can ever read.
    let (read_end, write_end) = new_pipe();
    close_fd(read_end);
    match write_fd(write_end, b"y\n") {
        Ok(n) => println!("write with no reader: wrote {n} bytes (not expected)"),
        Err(e) => println!("write with no reader: error \"{e}\" (EPIPE)"),
    }
    // The same write in a child process that puts SIGPIPE back to the
    // default, as most programs written in C have it.
    // UNSAFE: the child only sets the signal, writes and exits.
    let pid = unsafe { fork() };
    if pid == 0 {
        set_signal(SIGPIPE, SIG_DFL);
        let _ = write_fd(write_end, b"y\n");
        // UNSAFE: reached only if the write did not end the child.
        unsafe { _exit(0) };
    }
    close_fd(write_end);
    println!("the same in a child with SIGPIPE at the default: {} (13 is SIGPIPE)", wait_for(pid));
}

/// `conduit yes`: print y for ever, three ways.
///   (nothing)            println!: panics when nobody reads
///   --sigpipe-default    SIGPIPE back to the default: ends quietly, 141
///   --check-errors       checks each write: stops with exit code 0
pub fn yes(how: &str) {
    match how {
        "" => loop {
            println!("y");
        },
        "--sigpipe-default" => {
            set_signal(SIGPIPE, SIG_DFL);
            loop {
                println!("y");
            }
        }
        "--check-errors" => {
            let mut out = std::io::stdout().lock();
            loop {
                if let Err(e) = writeln!(out, "y") {
                    if e.kind() == ErrorKind::BrokenPipe {
                        std::process::exit(0); // the reader has gone: nothing left to do
                    }
                    crate::fail(&format!("write: {e}"));
                }
            }
        }
        _ => crate::fail("usage: conduit yes [--sigpipe-default | --check-errors]"),
    }
}

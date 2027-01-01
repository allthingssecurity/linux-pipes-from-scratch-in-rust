//! Chapter 1: `seq 100000 | wc -l` built by hand, the way a shell builds
//! it: one pipe, two child processes, dup2 to put the pipe's ends on their
//! doors 1 and 0, then exec to start the two programs.
use crate::sys::{_exit, close_fd, dup2, execvp, fork, new_pipe, wait_for, write_fd};
use std::ffi::{CString, c_char};

/// A program's name and arguments, as C strings, and the list of pointers
/// to them that execvp wants (ending with a null pointer).
struct Args {
    words: Vec<CString>,
    pointers: Vec<*const c_char>,
}

fn c_args(words: &[&str]) -> Args {
    let words: Vec<CString> = words.iter().map(|w| CString::new(*w).expect("no 0 byte")).collect();
    let mut pointers: Vec<*const c_char> = words.iter().map(|w| w.as_ptr()).collect();
    pointers.push(std::ptr::null());
    Args { words, pointers }
}

/// In a new child process: put `pipe_end` on door `door`, shut both of the
/// pipe's own doors, and become the program `args`. Returns the child's
/// process number (in the parent).
fn start(args: &Args, pipe_end: i32, door: i32, (read_end, write_end): (i32, i32)) -> i32 {
    // Everything the child needs is made before fork: the copy should only
    // call dup2, close, execvp, write and _exit.
    let message = format!("{}: not found\n", args.words[0].to_string_lossy());
    // UNSAFE: fork copies this process; the child below calls only the
    // functions named above, and never returns from this function.
    let pid = unsafe { fork() };
    if pid == 0 {
        // UNSAFE: this is the child; the pointers point into `args`.
        unsafe {
            dup2(pipe_end, door);
            close_fd(read_end);
            close_fd(write_end);
            execvp(args.pointers[0], args.pointers.as_ptr());
            // execvp returns only when it failed, as a shell's 127 says.
            let _ = write_fd(2, message.as_bytes());
            _exit(127);
        }
    }
    pid
}

/// Run `left | right`, built by hand, and say how each side ended.
fn pipeline(left: &[&str], right: &[&str]) {
    println!("-- {} | {}", left.join(" "), right.join(" "));
    let (left_args, right_args) = (c_args(left), c_args(right));
    let (read_end, write_end) = new_pipe();
    println!("pipe() gave read end {read_end}, write end {write_end}");
    let ends = (read_end, write_end);
    let left_pid = start(&left_args, write_end, 1, ends);
    let right_pid = start(&right_args, read_end, 0, ends);
    // The parent shuts its own copies of both ends: otherwise wc would
    // never see the end of its input.
    close_fd(read_end);
    close_fd(write_end);
    let (left_end, right_end) = (wait_for(left_pid), wait_for(right_pid));
    println!("{}: {left_end}, {}: {right_end}", left[0], right[0]);
}

/// `conduit byhand`: two pipelines built by hand.
pub fn byhand() {
    pipeline(&["seq", "100000"], &["wc", "-l"]);
    pipeline(&["no-such-program"], &["wc", "-l"]);
}

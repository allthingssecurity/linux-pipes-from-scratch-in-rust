//! The few things conduit asks of the operating system directly, because
//! Rust's standard library has no word for them. Each is declared here by
//! hand, as its C header declares it; `man 2 NAME` describes it.
use std::ffi::{c_char, c_int, c_void};
use std::io;

unsafe extern "C" {
    /// pipe(fds): make a pipe. fds[0] becomes its read end, fds[1] its
    /// write end. Returns 0, or -1 if it failed.
    fn pipe(fds: *mut c_int) -> c_int;
    /// fork(): make a copy of this process. The copy (the child) sees 0;
    /// the original (the parent) sees the child's process number.
    pub fn fork() -> c_int;
    /// dup2(old, new): make door `new` lead where door `old` leads.
    pub fn dup2(old: c_int, new: c_int) -> c_int;
    /// close(fd): shut one door of this process.
    fn close(fd: c_int) -> c_int;
    /// execvp(file, argv): replace this process's program with another one,
    /// found on the PATH. Returns only if that failed.
    pub fn execvp(file: *const c_char, argv: *const *const c_char) -> c_int;
    /// waitpid(pid, status, options): wait for a child to end; `status`
    /// says how it ended.
    fn waitpid(pid: c_int, status: *mut c_int, options: c_int) -> c_int;
    /// _exit(code): end this process at once.
    pub fn _exit(code: c_int) -> !;
    /// write(fd, buffer, n): write up to n bytes. Returns how many it wrote,
    /// or -1 for an error.
    fn write(fd: c_int, buffer: *const c_void, n: usize) -> isize;
}

/// A new pipe: (read end, write end).
pub fn new_pipe() -> (c_int, c_int) {
    let mut fds = [0; 2];
    // UNSAFE: fds has room for the two numbers pipe() writes.
    let r = unsafe { pipe(fds.as_mut_ptr()) };
    if r != 0 {
        crate::fail(&format!("pipe: {}", io::Error::last_os_error()));
    }
    (fds[0], fds[1])
}

/// Shut one door.
pub fn close_fd(fd: c_int) {
    // UNSAFE: only a number is passed; closing a door that is already
    // shut is an error that is ignored here.
    unsafe { close(fd) };
}

/// Turn the -1 of a failed call into the error it stands for.
fn check(r: isize) -> io::Result<usize> {
    if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r as usize) }
}

/// Write bytes into a door; returns how many went in.
pub fn write_fd(fd: c_int, bytes: &[u8]) -> io::Result<usize> {
    // UNSAFE: the kernel reads at most bytes.len() bytes from `bytes`.
    check(unsafe { write(fd, bytes.as_ptr().cast(), bytes.len()) })
}

/// Wait for a child process to end, and say how it ended.
pub fn wait_for(pid: c_int) -> String {
    let mut status = 0;
    // UNSAFE: status is a number that waitpid fills in.
    unsafe { waitpid(pid, &mut status, 0) };
    // The low 7 bits: the signal that killed it (0: none, it exited).
    // The next 8 bits: its exit code.
    let signal = status & 0x7f;
    if signal == 0 { format!("exit {}", (status >> 8) & 0xff) } else { format!("killed by signal {signal}") }
}

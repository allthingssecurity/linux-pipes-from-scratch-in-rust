//! The few things conduit asks of the operating system directly, because
//! Rust's standard library has no word for them. Each is declared here by
//! hand, as its C header declares it; `man 2 NAME` describes it.
// Some of these are used on one system only: no warning for the others.
#![allow(dead_code)]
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
    /// read(fd, buffer, n): read up to n bytes. Returns how many it read,
    /// 0 at end of file, or -1 for an error.
    fn read(fd: c_int, buffer: *mut c_void, n: usize) -> isize;
    /// fcntl(fd, command, ...): read or change a setting of an open door.
    fn fcntl(fd: c_int, command: c_int, ...) -> c_int;
    /// ioctl(fd, request, ...): ask a device or a pipe something special.
    fn ioctl(fd: c_int, request: std::ffi::c_ulong, ...) -> c_int;
    /// signal(number, what): set what happens when the signal arrives.
    /// Returns what was set before.
    fn signal(number: c_int, what: usize) -> usize;
    /// fpathconf(fd, name): a limit of an open file, such as PIPE_BUF.
    fn fpathconf(fd: c_int, name: c_int) -> std::ffi::c_long;
    /// poll(fds, n, timeout): wait until one of n doors is ready, or until
    /// `timeout` milliseconds have passed (-1: no time limit).
    fn poll(fds: *mut PollFd, n: NfdsT, timeout: c_int) -> c_int;
    /// kill(pid, signal): send a signal to a process.
    fn kill(pid: c_int, signal: c_int) -> c_int;
    /// getpagesize(): the size of one page of memory, in bytes.
    fn getpagesize() -> c_int;
    /// mkfifo(path, mode): make a named pipe at `path`.
    fn mkfifo(path: *const c_char, mode: ModeT) -> c_int;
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

/// Read bytes from a door into `buffer`; returns how many came (0: end of file).
pub fn read_fd(fd: c_int, buffer: &mut [u8]) -> io::Result<usize> {
    // UNSAFE: the kernel writes at most buffer.len() bytes into `buffer`.
    check(unsafe { read(fd, buffer.as_mut_ptr().cast(), buffer.len()) })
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

// ---- Settings of an open door (chapter 2) ----

/// fcntl commands: read and set a door's flags.
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
/// The flag "do not wait": a write into a full pipe, or a read from an
/// empty one, fails with EAGAIN at once instead of waiting.
#[cfg(target_os = "macos")]
pub const O_NONBLOCK: c_int = 0x4;
#[cfg(target_os = "linux")]
pub const O_NONBLOCK: c_int = 0o4000;
/// The ioctl request "how many bytes are waiting to be read?".
#[cfg(target_os = "macos")]
const FIONREAD: std::ffi::c_ulong = 0x4004_667f;
#[cfg(target_os = "linux")]
const FIONREAD: std::ffi::c_ulong = 0x541b;

/// Set a door not to wait (O_NONBLOCK).
pub fn set_nonblocking(fd: c_int) {
    // UNSAFE: two fcntl calls with plain numbers.
    unsafe {
        let flags = fcntl(fd, F_GETFL);
        fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    }
}

/// How many bytes are waiting in a pipe, to be read from this end.
pub fn bytes_waiting(fd: c_int) -> usize {
    let mut n: c_int = 0;
    // UNSAFE: FIONREAD writes one int into n.
    let r = unsafe { ioctl(fd, FIONREAD, &mut n as *mut c_int) };
    if r < 0 { 0 } else { n as usize }
}

// ---- Signals (chapter 3) ----

/// SIGPIPE: the signal a process gets when it writes into a pipe that
/// nobody can read any more. Its number is 13 on macOS and Linux.
pub const SIGPIPE: c_int = 13;
/// What to do with a signal: the default (for SIGPIPE: end the process),
/// or ignore it.
pub const SIG_DFL: usize = 0;
pub const SIG_IGN: usize = 1;

/// Set what happens on a signal; returns what was set before.
pub fn set_signal(number: c_int, what: usize) -> usize {
    // UNSAFE: SIG_DFL and SIG_IGN are the only values conduit passes.
    unsafe { signal(number, what) }
}

// ---- Limits (chapter 4) ----

/// The fpathconf name of PIPE_BUF.
#[cfg(target_os = "macos")]
const PC_PIPE_BUF: c_int = 6;
#[cfg(target_os = "linux")]
const PC_PIPE_BUF: c_int = 5;

/// PIPE_BUF for this pipe: writes this size or smaller are never cut.
pub fn pipe_buf(fd: c_int) -> usize {
    // UNSAFE: a plain number in, a number out.
    unsafe { fpathconf(fd, PC_PIPE_BUF) as usize }
}

// ---- Waiting on several doors (chapter 5) ----

/// One door for poll: which door, what to wait for (`events`), and what
/// poll found (`revents`).
#[repr(C)]
pub struct PollFd {
    pub fd: c_int,
    pub events: i16,
    pub revents: i16,
}
/// poll's count of doors: a 32-bit number on macOS, 64-bit on Linux.
#[cfg(target_os = "macos")]
type NfdsT = u32;
#[cfg(target_os = "linux")]
type NfdsT = std::ffi::c_ulong;
/// What poll can wait for, and report: bytes to read; room to write;
/// the other end closed (hang-up); an error.
pub const POLLIN: i16 = 0x1;
pub const POLLOUT: i16 = 0x4;
pub const POLLERR: i16 = 0x8;
pub const POLLHUP: i16 = 0x10;

/// Wait until one of the doors is ready, or `timeout_ms` passes (-1: no
/// time limit). Returns how many doors are ready.
pub fn wait_ready(fds: &mut [PollFd], timeout_ms: c_int) -> usize {
    // UNSAFE: fds has fds.len() entries, which poll reads and fills in.
    let r = unsafe { poll(fds.as_mut_ptr(), fds.len() as NfdsT, timeout_ms) };
    if r < 0 { crate::fail(&format!("poll: {}", io::Error::last_os_error())) } else { r as usize }
}

/// SIGKILL: the signal that ends a process at once; it cannot be ignored.
const SIGKILL: c_int = 9;

/// End a process at once.
pub fn kill_now(pid: u32) {
    // UNSAFE: only numbers are passed.
    unsafe { kill(pid as c_int, SIGKILL) };
}

// ---- Linux pipes inside (chapter 6) ----

/// The size of one page of memory: 4,096 bytes on most Linux machines,
/// 16,384 on a Mac with Apple silicon.
pub fn page_size() -> usize {
    // UNSAFE: no arguments.
    unsafe { getpagesize() as usize }
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    /// pipe2(fds, flags): pipe() with flags, such as O_DIRECT.
    fn pipe2(fds: *mut c_int, flags: c_int) -> c_int;
}

/// O_DIRECT for pipe2: a packet pipe. Its number differs between processors.
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const O_DIRECT: c_int = 0o200000;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const O_DIRECT: c_int = 0o40000;
/// fcntl commands: set and read the size of a pipe (Linux).
#[cfg(target_os = "linux")]
const F_SETPIPE_SZ: c_int = 1031;
#[cfg(target_os = "linux")]
const F_GETPIPE_SZ: c_int = 1032;

/// A new pipe made with flags: (read end, write end).
#[cfg(target_os = "linux")]
pub fn new_pipe_with(flags: c_int) -> (c_int, c_int) {
    let mut fds = [0; 2];
    // UNSAFE: fds has room for the two numbers pipe2() writes.
    let r = unsafe { pipe2(fds.as_mut_ptr(), flags) };
    if r != 0 {
        crate::fail(&format!("pipe2: {}", io::Error::last_os_error()));
    }
    (fds[0], fds[1])
}

/// The size of a pipe in bytes (Linux).
#[cfg(target_os = "linux")]
pub fn pipe_size(fd: c_int) -> usize {
    // UNSAFE: a plain fcntl call.
    unsafe { fcntl(fd, F_GETPIPE_SZ) as usize }
}

/// Ask for a pipe of `bytes` bytes (Linux). Returns the size the kernel
/// gave it, or the error.
#[cfg(target_os = "linux")]
pub fn set_pipe_size(fd: c_int, bytes: usize) -> io::Result<usize> {
    // UNSAFE: a plain fcntl call with a number.
    check(unsafe { fcntl(fd, F_SETPIPE_SZ, bytes as c_int) } as isize)
}

// ---- Moving pages instead of bytes (chapter 7, Linux) ----

/// One piece of memory for vmsplice: where it starts, how long it is.
#[cfg(target_os = "linux")]
#[repr(C)]
pub struct IoVec {
    pub base: *const u8,
    pub len: usize,
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    /// splice(in, in offset, out, out offset, n, flags): move up to n bytes
    /// from one door to another; one of them must be a pipe.
    pub fn splice(
        fd_in: c_int,
        off_in: *mut i64,
        fd_out: c_int,
        off_out: *mut i64,
        n: usize,
        flags: u32,
    ) -> isize;
    /// vmsplice(pipe, pieces, count, flags): put pages of this process's
    /// memory into a pipe.
    pub fn vmsplice(fd: c_int, pieces: *const IoVec, count: usize, flags: u32) -> isize;
    /// tee(in, out, n, flags): copy up to n bytes from one pipe into
    /// another, without taking them out of the first.
    pub fn tee(fd_in: c_int, fd_out: c_int, n: usize, flags: u32) -> isize;
    /// sendfile(out, in, offset, n): move up to n bytes from a file to `out`.
    pub fn sendfile(out: c_int, fd_in: c_int, offset: *mut i64, n: usize) -> isize;
    /// posix_memalign(where, alignment, size): memory that starts at a
    /// multiple of `alignment`.
    pub fn posix_memalign(out: *mut *mut u8, alignment: usize, size: usize) -> c_int;
}

/// The splice and vmsplice flag "do not wait": a call that would wait
/// returns at once with EAGAIN.
#[cfg(target_os = "linux")]
pub const SPLICE_F_NONBLOCK: u32 = 2;

/// Turn the -1 of a failed Linux call into its error (chapter 7's calls).
#[cfg(target_os = "linux")]
pub fn checked(r: isize) -> io::Result<usize> {
    check(r)
}

// ---- Named pipes and open doors (chapter 9) ----

/// File permissions for mkfifo: 16 bits on macOS, 32 on Linux.
#[cfg(target_os = "macos")]
type ModeT = u16;
#[cfg(target_os = "linux")]
type ModeT = u32;

/// Make a named pipe (FIFO) at `path`, readable and writable by you only.
pub fn make_fifo(path: &std::path::Path) -> io::Result<()> {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).expect("a path without 0 bytes");
    // UNSAFE: c is a path that ends with a 0 byte.
    check(unsafe { mkfifo(c.as_ptr(), 0o600) } as isize).map(|_| ())
}

/// The fcntl command "read the door's own flags": it fails if the door is shut.
const F_GETFD: c_int = 1;

/// Is this door open in this process?
pub fn is_open(fd: c_int) -> bool {
    // UNSAFE: a plain fcntl call.
    unsafe { fcntl(fd, F_GETFD) >= 0 }
}

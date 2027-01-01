//! Chapter 7: moving bytes without copying them. tee() and splice() (Linux)
//! move references to the pipe's pages; vmsplice() puts a program's own
//! page into a pipe; sendfile() and splice() take a file's pages. And
//! `conduit copy`, which is Rust's std::io::copy, for watching with strace.
#[cfg(target_os = "linux")]
use crate::commas;
#[cfg(target_os = "linux")]
use crate::sys::{
    self, IoVec, bytes_waiting, checked, close_fd, new_pipe, posix_memalign, read_fd, sendfile,
    set_nonblocking, vmsplice, write_fd,
};
#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;

/// Read what is in a pipe (up to 100 bytes), as text.
#[cfg(target_os = "linux")]
fn read_text(read_end: i32) -> String {
    let mut buffer = [0u8; 100];
    let n = read_fd(read_end, &mut buffer).expect("read");
    format!("{:?}", String::from_utf8_lossy(&buffer[..n]))
}

/// `conduit tee`: copy what is in pipe A into pipe B, without reading A.
#[cfg(target_os = "linux")]
pub fn tee() {
    let (a_read, a_write) = new_pipe();
    let (b_read, b_write) = new_pipe();
    write_fd(a_write, b"hello through tee\n").expect("write");
    println!("Pipe A holds {} bytes; pipe B is empty.", bytes_waiting(a_read));
    // UNSAFE: plain numbers: two pipes, a length, no flags.
    let n = checked(unsafe { sys::tee(a_read, b_write, 1000, 0) }).expect("tee");
    println!(
        "tee(A, B) copied {n} bytes. Bytes waiting: A {}, B {}",
        bytes_waiting(a_read),
        bytes_waiting(b_read)
    );
    println!("read B: {}", read_text(b_read));
    println!("read A: {}", read_text(a_read));
    for fd in [a_read, a_write, b_read, b_write] {
        close_fd(fd);
    }
}

/// A file of `size` bytes in the current folder, open for reading.
#[cfg(target_os = "linux")]
fn make_file(name: &str, size: usize) -> std::fs::File {
    std::fs::write(name, vec![b'f'; size]).expect("write the file");
    std::fs::File::open(name).expect("open the file")
}

/// Move a whole file into a pipe with sendfile() or splice(). After each
/// call the program reads the pipe empty. Returns what each call moved,
/// and what was read.
#[cfg(target_os = "linux")]
fn file_into_pipe(file: &std::fs::File, with_splice: bool) -> (Vec<String>, usize) {
    let (read_end, write_end) = new_pipe();
    let (mut offset, mut calls, mut got) = (0i64, Vec::new(), 0);
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        // UNSAFE: `offset` is a number the call moves on; the doors are open.
        let r = unsafe {
            if with_splice {
                sys::splice(file.as_raw_fd(), &mut offset, write_end, std::ptr::null_mut(), 1 << 20, 0)
            } else {
                sendfile(write_end, file.as_raw_fd(), &mut offset, 1 << 20)
            }
        };
        let moved = match checked(r) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => crate::fail(&format!("sendfile or splice: {e}")),
        };
        calls.push(commas(moved));
        let mut left = moved;
        while left > 0 {
            let n = read_fd(read_end, &mut buffer).expect("read");
            left -= n;
            got += n;
        }
    }
    close_fd(read_end);
    close_fd(write_end);
    (calls, got)
}

/// vmsplice() puts the page itself into the pipe, not a copy: a change to
/// the page after the call is what the reader gets.
#[cfg(target_os = "linux")]
fn your_page() {
    let mut start = std::ptr::null_mut();
    // UNSAFE: one page, starting at a page boundary (checked).
    if unsafe { posix_memalign(&mut start, 4096, 4096) } != 0 {
        crate::fail("no memory");
    }
    // UNSAFE: the page is 4,096 bytes and belongs to no one else. It is
    // never freed: the pipe may still hold it.
    let page = unsafe { std::slice::from_raw_parts_mut(start, 4096) };
    page[..5].copy_from_slice(b"hello");
    let (read_end, write_end) = new_pipe();
    let piece = IoVec { base: page.as_ptr(), len: 5 };
    // UNSAFE: one piece of the page, which stays alive.
    let n = checked(unsafe { vmsplice(write_end, &piece, 1, 0) }).expect("vmsplice");
    println!("vmsplice() put {n} bytes of a page holding \"hello\" into a pipe.");
    page[..5].copy_from_slice(b"HELLO");
    println!("Then the program changed its page to \"HELLO\", and the reader read: {}", read_text(read_end));
    close_fd(read_end);
    close_fd(write_end);
}

/// `conduit splice`.
#[cfg(target_os = "linux")]
pub fn splice() {
    // From a pipe to /dev/null: the pages are passed on, never read.
    let (read_end, write_end) = new_pipe();
    set_nonblocking(write_end);
    let mut filled = 0;
    while let Ok(n) = write_fd(write_end, &[b'z'; 4096]) {
        filled += n;
    }
    let null = std::fs::OpenOptions::new().write(true).open("/dev/null").expect("/dev/null");
    let none = std::ptr::null_mut();
    // UNSAFE: no offsets: neither end is a file with positions.
    let moved =
        checked(unsafe { sys::splice(read_end, none, null.as_raw_fd(), none, 1 << 20, 0) }).expect("splice");
    println!("A full pipe: {} bytes. splice() to /dev/null moved {}.", commas(filled), commas(moved));
    println!("Bytes left in the pipe: {}", bytes_waiting(read_end));
    close_fd(read_end);
    close_fd(write_end);
    // From a file into a pipe, two ways.
    let file = make_file("file-200000.txt", 200_000);
    println!("A file of 200,000 bytes into a pipe; after each call, conduit reads the pipe empty:");
    for (name, with_splice) in [("sendfile()", false), ("splice()", true)] {
        let (calls, got) = file_into_pipe(&file, with_splice);
        println!("  {name:<11} calls moved {}; read in all: {}", calls.join(", "), commas(got));
    }
    let _ = std::fs::remove_file("file-200000.txt");
    your_page();
}

/// `conduit copy`: copy standard input to standard output with Rust's
/// std::io::copy (on Linux, between two pipes, it uses splice()).
pub fn copy() {
    let (mut input, mut output) = (std::io::stdin().lock(), std::io::stdout().lock());
    if let Err(e) = std::io::copy(&mut input, &mut output) {
        crate::fail(&format!("copy: {e}"));
    }
}

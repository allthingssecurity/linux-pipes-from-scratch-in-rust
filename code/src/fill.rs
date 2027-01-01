//! Chapter 2: how many bytes a pipe holds, and what a writer does when
//! the pipe is full: it waits until the reader makes room.
use crate::commas;
use crate::sys::{bytes_waiting, close_fd, new_pipe, read_fd, set_nonblocking, write_fd};
use std::io::ErrorKind;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

/// Write `size`-byte pieces into a write end that does not wait, until the
/// pipe is full. Returns how many writes went in and how many bytes.
fn fill_up(write_end: i32, size: usize) -> (usize, usize) {
    let piece = vec![b'x'; size];
    let (mut writes, mut bytes) = (0, 0);
    loop {
        match write_fd(write_end, &piece) {
            Ok(n) => {
                writes += 1;
                bytes += n;
            }
            // "Would block": the pipe is full, and this end does not wait.
            Err(e) if e.kind() == ErrorKind::WouldBlock => return (writes, bytes),
            Err(e) => crate::fail(&format!("write: {e}")),
        }
    }
}

/// Fill a new pipe with pieces of one size, and say how much went in.
fn fill_new_pipe(size: usize) {
    let (read_end, write_end) = new_pipe();
    set_nonblocking(write_end);
    let (writes, bytes) = fill_up(write_end, size);
    let label = format!("writes of {} byte{}:", commas(size), if size == 1 { "" } else { "s" });
    println!(
        "  {label:<24} {:>6} went in, {:>6} bytes; then the pipe was full",
        commas(writes),
        commas(bytes)
    );
    println!("  {:<24} bytes waiting to be read (FIONREAD): {}", "", commas(bytes_waiting(read_end)));
    close_fd(read_end);
    close_fd(write_end);
}

/// The buffer size macOS reports for a pipe (st_blksize): it starts small
/// and grows when a write does not fit.
#[cfg(target_os = "macos")]
fn mac_buffer(fd: i32) -> usize {
    use std::os::fd::BorrowedFd;
    use std::os::unix::fs::MetadataExt;
    // UNSAFE: fd is open for as long as this borrow lives.
    let door = unsafe { BorrowedFd::borrow_raw(fd) };
    let copy = door.try_clone_to_owned().expect("a second door");
    std::fs::File::from(copy).metadata().map(|m| m.blksize() as usize).unwrap_or(0)
}

/// On a Mac: the pipe's buffer starts at 16 KiB and grows to 64 KiB.
#[cfg(target_os = "macos")]
fn mac_growth() {
    let (read_end, write_end) = new_pipe();
    set_nonblocking(write_end);
    let before = mac_buffer(read_end);
    fill_up(write_end, 4096);
    println!("On this Mac, the pipe's buffer (st_blksize) was {} bytes when new,", commas(before));
    println!("and {} bytes once it was full.", commas(mac_buffer(read_end)));
    close_fd(read_end);
    close_fd(write_end);
}

/// A writer thread that waits: nobody reads, so it stops when the pipe is
/// full, and goes on only when the reader makes room.
fn waiting_writer() {
    const TOTAL: usize = 1 << 20;
    let (read_end, write_end) = new_pipe();
    let written = Arc::new(AtomicUsize::new(0));
    let count = written.clone();
    let writer = thread::spawn(move || {
        let piece = [b'x'; 4096];
        while count.load(Relaxed) < TOTAL {
            let n = write_fd(write_end, &piece).expect("write");
            count.fetch_add(n, Relaxed);
        }
    });
    let pause = || thread::sleep(Duration::from_millis(200));
    println!("A thread writes 1 MiB into a new pipe, 4,096 bytes at a time. Nobody reads.");
    pause();
    println!(
        "  after 0.2 s: {} bytes written; the thread waits inside write()",
        commas(written.load(Relaxed))
    );
    let mut buffer = vec![0u8; 4096];
    let got = read_fd(read_end, &mut buffer).expect("read");
    pause();
    println!(
        "  read {} bytes; 0.2 s later: {} bytes written, and it waits again",
        commas(got),
        commas(written.load(Relaxed))
    );
    let mut rest = got;
    while rest < TOTAL {
        rest += read_fd(read_end, &mut buffer).expect("read");
    }
    writer.join().expect("the writer thread");
    println!("  read everything: the thread finished; {} bytes written", commas(written.load(Relaxed)));
    close_fd(read_end);
    close_fd(write_end);
}

/// `conduit fill`.
pub fn fill() {
    println!("A new pipe, its write end set not to wait (O_NONBLOCK): a write into");
    println!("a full pipe fails at once with \"would block\" (EAGAIN).");
    fill_new_pipe(4096);
    fill_new_pipe(1);
    #[cfg(target_os = "macos")]
    mac_growth();
    println!();
    waiting_writer();
}

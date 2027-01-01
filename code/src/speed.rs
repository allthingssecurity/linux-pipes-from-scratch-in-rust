//! Chapter 7: how fast bytes move through a pipe between two threads. On
//! every system: plain write() and read(). On Linux also a bigger pipe,
//! vmsplice() (the pipe takes the writer's own pages) and splice() (the
//! reader passes the pages on without reading them).
#[cfg(target_os = "linux")]
use crate::sys::{IoVec, SPLICE_F_NONBLOCK, checked, posix_memalign, set_pipe_size, splice, vmsplice};
use crate::sys::{close_fd, new_pipe, read_fd, write_fd};
use std::thread;
use std::time::Instant;

/// Bytes moved in each run, and runs per way (the best one counts: a slower
/// run means something else used the processor for a while).
const TOTAL: usize = 1 << 30;
const RUNS: usize = 7;
const KIB: usize = 1024;

/// How the writer puts bytes into the pipe.
#[derive(Clone, Copy, PartialEq)]
enum Writer {
    /// write(): the kernel copies the bytes into the pipe's pages.
    Write,
    /// vmsplice(): the pipe takes the writer's own pages; nothing is copied.
    #[cfg(target_os = "linux")]
    Vmsplice,
}

/// How the reader takes bytes out.
#[derive(Clone, Copy, PartialEq)]
enum Reader {
    /// read(): the kernel copies the bytes out of the pipe's pages.
    Read,
    /// splice() to /dev/null: the pages go on without being read. Neither
    /// side waits: a call that would wait returns at once and is tried again.
    #[cfg(target_os = "linux")]
    SpliceToNull,
}

/// One way to move the bytes. (On a Mac only the piece size is used.)
#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Way {
    piece: usize,
    pipe: Option<usize>,
    writer: Writer,
    reader: Reader,
}

/// Memory for the writer or the reader, starting at a page boundary (for
/// vmsplice, whole pages). It is never freed: conduit ends soon after.
fn memory(size: usize) -> &'static mut [u8] {
    #[cfg(target_os = "linux")]
    {
        let mut start = std::ptr::null_mut();
        // UNSAFE: posix_memalign gives `size` bytes, or fails (checked).
        if unsafe { posix_memalign(&mut start, 4096, size) } != 0 {
            crate::fail("no memory");
        }
        // UNSAFE: the memory is `size` bytes long and belongs to no one else.
        let bytes = unsafe { std::slice::from_raw_parts_mut(start, size) };
        bytes.fill(b'x');
        bytes
    }
    #[cfg(not(target_os = "linux"))]
    Box::leak(vec![b'x'; size].into_boxed_slice())
}

/// The writer's side: put TOTAL bytes into the pipe, then shut it.
fn write_all(way: Way, write_end: i32) {
    #[cfg(target_os = "linux")]
    if way.writer == Writer::Vmsplice {
        // Two halves, each as big as the pipe: when the second half is in
        // the pipe, the first has left it, and may be filled again.
        let halves = memory(2 * way.piece);
        // When the reader does not wait, the writer does not wait either.
        let flags = if way.reader == Reader::Read { 0 } else { SPLICE_F_NONBLOCK };
        let mut sent = 0;
        while sent < TOTAL {
            let half = &halves[(sent / way.piece % 2) * way.piece..][..way.piece];
            let mut done = 0;
            while done < half.len() {
                let piece = IoVec { base: half[done..].as_ptr(), len: half.len() - done };
                // UNSAFE: one piece of memory that stays alive until conduit ends.
                match checked(unsafe { vmsplice(write_end, &piece, 1, flags) }) {
                    Ok(n) => done += n,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(e) => crate::fail(&format!("vmsplice: {e}")),
                }
            }
            sent += half.len();
        }
        close_fd(write_end);
        return;
    }
    let piece = memory(way.piece);
    let mut sent = 0;
    while sent < TOTAL {
        sent += write_fd(write_end, piece).expect("write");
    }
    close_fd(write_end);
}

/// The reader's side: take bytes out until end of file. Returns how many.
fn read_all(way: Way, read_end: i32) -> usize {
    let mut got = 0;
    #[cfg(target_os = "linux")]
    if way.reader == Reader::SpliceToNull {
        let null = std::fs::OpenOptions::new().write(true).open("/dev/null").expect("/dev/null");
        let null = std::os::fd::AsRawFd::as_raw_fd(&null);
        let none = std::ptr::null_mut();
        loop {
            // UNSAFE: no offsets: neither end is a file with positions.
            match checked(unsafe { splice(read_end, none, null, none, way.piece, SPLICE_F_NONBLOCK) }) {
                Ok(0) => return got,
                Ok(n) => got += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(e) => crate::fail(&format!("splice: {e}")),
            }
        }
    }
    let buffer = memory(way.piece);
    loop {
        match read_fd(read_end, buffer).expect("read") {
            0 => return got,
            n => got += n,
        }
    }
}

/// One run: GB per second (a GB is 1,000,000,000 bytes).
fn one_run(way: Way) -> f64 {
    let (read_end, write_end) = new_pipe();
    #[cfg(target_os = "linux")]
    if let Some(size) = way.pipe {
        set_pipe_size(write_end, size).expect("F_SETPIPE_SZ");
    }
    let start = Instant::now();
    let writer = thread::spawn(move || write_all(way, write_end));
    let got = read_all(way, read_end);
    writer.join().expect("the writer thread");
    let seconds = start.elapsed().as_secs_f64();
    close_fd(read_end);
    if got != TOTAL {
        crate::fail(&format!("WRONG: {got} bytes arrived, not {TOTAL}"));
    }
    got as f64 / seconds / 1e9
}

/// The best of RUNS runs of each way. The ways take turns, round after
/// round, so that a busy moment on the machine slows all of them alike.
fn best_of_each(ways: &[Way]) -> Vec<f64> {
    let mut best = vec![0.0f64; ways.len()];
    for _ in 0..RUNS {
        for (k, way) in ways.iter().enumerate() {
            best[k] = best[k].max(one_run(*way));
        }
    }
    best
}

/// A speed in words, in wide steps.
fn speed_words(gb_per_second: f64) -> &'static str {
    match gb_per_second {
        s if s < 1.0 => "under 1 GB/s",
        s if s < 20.0 => "a few GB/s (between 1 and 20)",
        _ => "over 20 GB/s",
    }
}

/// How much faster `speed` is than `yardstick`, in words, in wide steps.
#[cfg(target_os = "linux")]
fn ratio_words(speed: f64, yardstick: f64) -> &'static str {
    match speed / yardstick {
        r if r < 0.8 => "slower",
        r if r < 1.2 => "about as fast (within 1.2 times)",
        r if r < 5.0 => "1.2 to 5 times as fast",
        _ => "over 5 times as fast",
    }
}

/// Plain write() and read(), in pieces of `piece` bytes.
fn plain(piece: usize, pipe: Option<usize>) -> Way {
    Way { piece, pipe, writer: Writer::Write, reader: Reader::Read }
}

/// The ways to compare: on every system the first; on Linux five more.
fn ways() -> Vec<Way> {
    #[allow(unused_mut)]
    let mut list = vec![plain(256 * KIB, None)];
    #[cfg(target_os = "linux")]
    {
        let base = plain(256 * KIB, Some(256 * KIB));
        let vmspliced = Way { writer: Writer::Vmsplice, ..base };
        let spliced = Way { reader: Reader::SpliceToNull, ..vmspliced };
        list.extend([plain(16 * KIB, None), plain(256 * KIB, Some(1 << 20)), base, vmspliced, spliced]);
    }
    list
}

/// `conduit speed`.
pub fn speed() {
    println!("Two threads move 1 GiB through a pipe; each speed is the best of {RUNS} runs.");
    let best = best_of_each(&ways());
    println!("  write() and read(), 256 KiB pieces, the pipe as it comes:");
    println!("      {}", speed_words(best[0]));
    #[cfg(not(target_os = "linux"))]
    println!("Bigger pipes, vmsplice() and splice() exist only on Linux.");
    #[cfg(target_os = "linux")]
    linux(&best);
}

/// The rows only Linux can run, against their yardsticks.
#[cfg(target_os = "linux")]
fn linux(best: &[f64]) {
    let row =
        |label: &str, speed: f64, against: f64| println!("  {label}\n      {}", ratio_words(speed, against));
    println!("Against that first line:");
    row("write() and read(), 16 KiB pieces, the pipe as it comes (64 KiB):", best[1], best[0]);
    row("write() and read(), 256 KiB pieces, the pipe raised to 1 MiB:", best[2], best[0]);
    println!("Fewer copies. Pieces of 256 KiB and a pipe of 256 KiB, against write() and read():");
    row("vmsplice() the writer's pages into the pipe, read():", best[4], best[3]);
    row("vmsplice(), then splice() the pages on to /dev/null, nobody waits:", best[5], best[3]);
}

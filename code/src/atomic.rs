//! Chapter 4: many writers, one pipe. Four processes each write records of
//! one letter (AAAA..., BBBB..., CCCC..., DDDD...), one write() per
//! record. The reader looks for records that were cut: a run of one letter
//! whose length is not a whole number of records.
use crate::commas;
use crate::sys::{_exit, close_fd, fork, new_pipe, pipe_buf, read_fd, wait_for, write_fd};

const WRITERS: usize = 4;
/// Bytes written per record size, by all writers together.
const TOTAL: usize = 16 << 20;

/// Start a writer process: `records` writes of `size` bytes of `letter`.
fn start_writer(read_end: i32, write_end: i32, letter: u8, size: usize, records: usize) -> i32 {
    let record = vec![letter; size];
    // UNSAFE: the child only closes, writes and exits.
    let pid = unsafe { fork() };
    if pid == 0 {
        close_fd(read_end);
        for _ in 0..records {
            if write_fd(write_end, &record).ok() != Some(size) {
                // UNSAFE: end the child; exit code 3 means "a write failed".
                unsafe { _exit(3) };
            }
        }
        // UNSAFE: end the child here, without running the parent's code.
        unsafe { _exit(0) };
    }
    pid
}

/// Follows each writer's records through the bytes read. The bytes of one
/// letter come out in the order they were written, so counting them tells
/// where each record starts and ends. A record is cut when another letter
/// comes in before it is complete; each cut record is counted once.
struct Runs {
    letter: u8,
    seen: [usize; 256],
    broken: [bool; 256],
    cut: usize,
}

impl Runs {
    fn add(&mut self, bytes: &[u8], size: usize) {
        for &b in bytes {
            if b != self.letter {
                self.end(size);
                self.letter = b;
            }
            let i = b as usize;
            self.seen[i] += 1;
            // The last byte of a record: was the record cut on the way?
            if self.seen[i].is_multiple_of(size) && self.broken[i] {
                self.cut += 1;
                self.broken[i] = false;
            }
        }
    }
    /// Another letter comes next: if this letter's record is not complete,
    /// it has been cut.
    fn end(&mut self, size: usize) {
        let i = self.letter as usize;
        if !self.seen[i].is_multiple_of(size) {
            self.broken[i] = true;
        }
    }
}

/// Run four writers with one record size; read `read_size` bytes at a
/// time. Returns the share of records that were cut (0.0 to 1.0).
fn cut_share(size: usize, read_size: usize) -> f64 {
    let records = TOTAL / WRITERS / size;
    let (read_end, write_end) = new_pipe();
    let pids: Vec<i32> =
        (0..WRITERS).map(|k| start_writer(read_end, write_end, b'A' + k as u8, size, records)).collect();
    close_fd(write_end);
    let mut buffer = vec![0u8; read_size];
    let mut runs = Runs { letter: 0, seen: [0; 256], broken: [false; 256], cut: 0 };
    loop {
        let n = read_fd(read_end, &mut buffer).expect("read");
        if n == 0 {
            break;
        }
        runs.add(&buffer[..n], size);
    }
    close_fd(read_end);
    for pid in pids {
        let end = wait_for(pid);
        if end != "exit 0" {
            crate::fail(&format!("a writer ended with {end}"));
        }
    }
    runs.cut as f64 / (records * WRITERS) as f64
}

/// A share of the records, in words, in wide steps.
fn share_words(share: f64) -> &'static str {
    match share {
        0.0 => "none",
        s if s < 0.01 => "a few (under 1 in 100)",
        s if s < 0.1 => "some (1 to 10 in 100)",
        _ => "many (over 10 in 100)",
    }
}

/// `conduit atomic`.
pub fn atomic() {
    let (read_end, write_end) = new_pipe();
    let limit = pipe_buf(read_end);
    close_fd(read_end);
    close_fd(write_end);
    println!("PIPE_BUF here: {} bytes", commas(limit));
    println!("{WRITERS} processes write records of one letter each into one pipe, one write()");
    println!("per record, {} MiB in all; the reader reads 1,000 bytes at a time.", TOTAL >> 20);
    for size in [limit, 2 * limit] {
        let share = cut_share(size, 1000);
        println!("  records of {:>5} bytes: records cut: {}", commas(size), share_words(share));
    }
}

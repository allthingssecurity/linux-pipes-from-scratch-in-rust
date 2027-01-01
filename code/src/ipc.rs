//! Chapter 10: what one small message costs, sent there and back between
//! two threads (as it would be between two programs): through two pipes,
//! through a Unix socket, and through rings in shared memory where both
//! sides keep checking instead of sleeping.
use crate::sys::{close_fd, new_pipe, read_fd, write_fd};
use std::cell::UnsafeCell;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicUsize, Ordering::Acquire, Ordering::Release};
use std::thread;
use std::time::Instant;

/// Round trips per run, and the size of one message.
const TRIPS: usize = 20_000;
const SIZE: usize = 64;

/// Through two pipes: one each way.
fn with_pipes() -> f64 {
    let (to_read, to_write) = new_pipe();
    let (back_read, back_write) = new_pipe();
    let echo = thread::spawn(move || {
        let mut message = [0u8; SIZE];
        for _ in 0..TRIPS {
            read_fd(to_read, &mut message).expect("read");
            write_fd(back_write, &message).expect("write");
        }
    });
    let start = Instant::now();
    let mut message = [7u8; SIZE];
    for _ in 0..TRIPS {
        write_fd(to_write, &message).expect("write");
        read_fd(back_read, &mut message).expect("read");
    }
    let seconds = start.elapsed().as_secs_f64();
    echo.join().expect("the echo thread");
    for fd in [to_read, to_write, back_read, back_write] {
        close_fd(fd);
    }
    seconds
}

/// Through one Unix socket: a connection that carries bytes both ways.
fn with_socket() -> f64 {
    let (mut here, mut there) = UnixStream::pair().expect("a socket pair");
    let echo = thread::spawn(move || {
        let mut message = [0u8; SIZE];
        for _ in 0..TRIPS {
            there.read_exact(&mut message).expect("read");
            there.write_all(&message).expect("write");
        }
    });
    let start = Instant::now();
    let mut message = [7u8; SIZE];
    for _ in 0..TRIPS {
        here.write_all(&message).expect("write");
        here.read_exact(&mut message).expect("read");
    }
    let seconds = start.elapsed().as_secs_f64();
    echo.join().expect("the echo thread");
    seconds
}

/// A ring of 16 message slots in memory both threads share: a pipe's
/// ring without the kernel. One thread puts messages in, one takes them
/// out; `head` counts messages put in, `tail` messages taken out.
struct Ring {
    slots: UnsafeCell<[[u8; SIZE]; 16]>,
    head: AtomicUsize,
    tail: AtomicUsize,
}

// UNSAFE: one thread only writes slots between tail and head + 16, the
// other only reads slots between tail and head; head and tail say which.
unsafe impl Sync for Ring {}

impl Ring {
    fn new() -> Ring {
        Ring { slots: UnsafeCell::new([[0; SIZE]; 16]), head: AtomicUsize::new(0), tail: AtomicUsize::new(0) }
    }
    /// Put a message in; while the ring is full, keep checking.
    fn put(&self, message: &[u8; SIZE]) {
        let head = self.head.load(Acquire);
        while head - self.tail.load(Acquire) == 16 {
            std::hint::spin_loop();
        }
        // UNSAFE: slot head % 16 is free, and only this thread writes it.
        unsafe { (*self.slots.get())[head % 16] = *message };
        self.head.store(head + 1, Release);
    }
    /// Take a message out; while the ring is empty, keep checking.
    fn take(&self, message: &mut [u8; SIZE]) {
        let tail = self.tail.load(Acquire);
        while self.head.load(Acquire) == tail {
            std::hint::spin_loop();
        }
        // UNSAFE: slot tail % 16 holds a message, and the writer leaves it alone.
        *message = unsafe { (*self.slots.get())[tail % 16] };
        self.tail.store(tail + 1, Release);
    }
}

/// Through two rings in shared memory, one each way.
fn with_shared_memory() -> f64 {
    let (to, back) = (Ring::new(), Ring::new());
    thread::scope(|s| {
        s.spawn(|| {
            let mut message = [0u8; SIZE];
            for _ in 0..TRIPS {
                to.take(&mut message);
                back.put(&message);
            }
        });
        let start = Instant::now();
        let mut message = [7u8; SIZE];
        for _ in 0..TRIPS {
            to.put(&message);
            back.take(&mut message);
        }
        start.elapsed().as_secs_f64()
    })
}

/// The shortest of three runs.
fn best(way: fn() -> f64) -> f64 {
    (0..3).map(|_| way()).fold(f64::INFINITY, f64::min)
}

/// How a cost compares with the pipe's, in words, in wide steps.
fn cost_words(cost: f64, pipe: f64) -> &'static str {
    match cost / pipe {
        r if r < 0.2 => "over 5 times cheaper",
        r if r < 0.5 => "2 to 5 times cheaper",
        r if r < 2.0 => "about the same (within 2 times)",
        _ => "over 2 times dearer",
    }
}

/// `conduit ipc`.
pub fn ipc() {
    println!("Two threads send a {SIZE}-byte message there and back {} times;", crate::commas(TRIPS));
    println!("each way is the best of 3 runs. The cost of one round trip:");
    let pipe = best(with_pipes);
    println!("  two pipes:                          (the yardstick)");
    println!("  a Unix socket:                      {}", cost_words(best(with_socket), pipe));
    println!("  shared memory, both sides checking: {}", cost_words(best(with_shared_memory), pipe));
}

//! Chapter 6 (Linux): a Linux pipe is a ring of 16 slots, and each slot
//! holds one page (4,096 bytes). A small write is added to the last
//! slot's page when it fits there; otherwise it takes a new slot. In a
//! packet pipe (O_DIRECT) every write takes a slot of its own.
use crate::commas;
use crate::sys::{
    O_DIRECT, close_fd, new_pipe, new_pipe_with, page_size, pipe_size, read_fd, set_nonblocking, write_fd,
};
use std::io::ErrorKind;

/// Write `size`-byte pieces until the pipe is full (its write end does
/// not wait). Returns how many writes went in and how many bytes.
fn fill_up(write_end: i32, size: usize) -> (usize, usize) {
    let piece = vec![b'x'; size];
    let (mut writes, mut bytes) = (0, 0);
    loop {
        match write_fd(write_end, &piece) {
            Ok(n) => {
                writes += 1;
                bytes += n;
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => return (writes, bytes),
            Err(e) => crate::fail(&format!("write: {e}")),
        }
    }
}

/// A new pipe (with `flags`), its write end set not to wait, with
/// `first` written into it already. Fill it with `size`-byte writes.
fn fill_new(flags: i32, first: &[u8], size: usize) -> (usize, usize) {
    let (read_end, write_end) = new_pipe_with(flags);
    set_nonblocking(write_end);
    if !first.is_empty() {
        write_fd(write_end, first).expect("the first write");
    }
    let filled = fill_up(write_end, size);
    close_fd(read_end);
    close_fd(write_end);
    filled
}

/// One line of the table: writes of one size into a new pipe.
fn row(label: &str, flags: i32, size: usize) {
    let (writes, bytes) = fill_new(flags, b"", size);
    println!("  {label:<26} {:>7} writes  {:>7} bytes", commas(writes), commas(bytes));
}

/// Write some short messages, then read with reads of 100 bytes; print
/// what each read got.
fn messages(flags: i32, words: &[&str], reads: usize) {
    let (read_end, write_end) = new_pipe_with(flags);
    for w in words {
        write_fd(write_end, w.as_bytes()).expect("write");
    }
    let quoted: Vec<String> = words.iter().map(|w| format!("{w:?}")).collect();
    let mut got = Vec::new();
    let mut buffer = [0u8; 100];
    for _ in 0..reads {
        let n = read_fd(read_end, &mut buffer).expect("read");
        got.push(format!("{:?}", String::from_utf8_lossy(&buffer[..n])));
    }
    println!("  wrote {}; reads of 100 bytes got {}", quoted.join(", "), got.join(", "));
    close_fd(read_end);
    close_fd(write_end);
}

/// `conduit slots`.
pub fn slots() {
    let (read_end, write_end) = new_pipe();
    let (size, page) = (pipe_size(write_end), page_size());
    close_fd(read_end);
    close_fd(write_end);
    println!("A new pipe holds {} bytes (F_GETPIPE_SZ): {} slots of one page,", commas(size), size / page);
    println!("and a page here is {} bytes.", commas(page));
    println!("Fill a new pipe with writes of one size, until it is full:");
    row("writes of 1 byte", 0, 1);
    row("writes of 100 bytes", 0, 100);
    row("writes of 3,000 bytes", 0, 3000);
    row("writes of 4,096 bytes", 0, 4096);
    let (writes, bytes) = fill_new(0, b"x", 4096);
    println!(
        "  {:<26} {:>7} writes  {:>7} bytes",
        "1 byte, then 4,096 bytes",
        commas(writes),
        commas(1 + bytes)
    );
    println!("Small writes share a page; a read takes what is there:");
    messages(0, &["a", "bb", "ccc"], 1);
}

/// `conduit packet`: a packet pipe, made with pipe2(O_DIRECT).
pub fn packet() {
    println!("A packet pipe (pipe2 with O_DIRECT): every write is a packet in a slot");
    println!("of its own, and a read returns one packet.");
    row("writes of 1 byte", O_DIRECT, 1);
    messages(O_DIRECT, &["a", "bb", "ccc"], 3);
    // A packet bigger than a page is cut into pages.
    let (read_end, write_end) = new_pipe_with(O_DIRECT);
    write_fd(write_end, &[b'y'; 5000]).expect("write");
    let mut big = vec![0u8; 10000];
    let first = read_fd(read_end, &mut big).expect("read");
    let second = read_fd(read_end, &mut big).expect("read");
    println!(
        "  one write of 5,000 bytes; reads of 10,000 bytes got {}, then {}",
        commas(first),
        commas(second)
    );
    // A read shorter than the packet: the rest of that packet is lost.
    write_fd(write_end, b"hello").expect("write");
    write_fd(write_end, b"world").expect("write");
    let mut two = [0u8; 2];
    let n = read_fd(read_end, &mut two).expect("read");
    let mut buffer = [0u8; 100];
    let m = read_fd(read_end, &mut buffer).expect("read");
    println!(
        "  wrote \"hello\", \"world\"; a read of 2 bytes got {:?}, the next read got {:?}",
        String::from_utf8_lossy(&two[..n]),
        String::from_utf8_lossy(&buffer[..m])
    );
    close_fd(read_end);
    close_fd(write_end);
}

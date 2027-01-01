//! Chapter 9: a named pipe (a FIFO) is a pipe with a name in a folder.
//! Any program that knows the name can open it. Opening it for reading
//! waits until some program opens it for writing, and the other way round.
use crate::commas;
use crate::sys::{O_NONBLOCK, make_fifo, set_nonblocking, write_fd};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::thread;
use std::time::Duration;

/// An error's own words, without the "(os error N)" at their end.
fn words(e: &std::io::Error) -> String {
    let text = e.to_string();
    text.split(" (os error").next().unwrap_or("").to_string()
}

/// Open the FIFO in a way that does not wait (O_NONBLOCK), and say what happened.
fn open_without_waiting(path: &Path, write: bool) {
    let mut how = OpenOptions::new();
    how.read(!write).write(write).custom_flags(O_NONBLOCK);
    let what = if write { "for writing, nobody reading" } else { "for reading, nobody writing" };
    match how.open(path) {
        Ok(_) => println!("  open {what}, without waiting: opened at once"),
        Err(e) => println!("  open {what}, without waiting: refused: {} (ENXIO)", words(&e)),
    }
}

/// A reader thread opens the FIFO and waits; the writer opens it 0.5 s later.
fn open_and_wait(path: &Path) {
    let writer_started = Arc::new(AtomicBool::new(false));
    let flag = writer_started.clone();
    let reader_path = path.to_path_buf();
    let reader = thread::spawn(move || {
        let mut fifo = File::open(&reader_path).expect("open for reading");
        let writer_was_opening = flag.load(SeqCst);
        let mut text = String::new();
        fifo.read_to_string(&mut text).expect("read");
        (writer_was_opening, text)
    });
    thread::sleep(Duration::from_millis(500));
    writer_started.store(true, SeqCst);
    let mut fifo = OpenOptions::new().write(true).open(path).expect("open for writing");
    fifo.write_all(b"hello through a fifo\n").expect("write");
    drop(fifo);
    let (waited, text) = reader.join().expect("the reader thread");
    println!("A thread opens it for reading; 0.5 s later the main thread opens it for writing.");
    println!(
        "  the reader's open() returned only after the writer's open() began: {}",
        if waited { "yes" } else { "no" }
    );
    println!("  the reader read: {text:?}");
}

/// How many bytes the FIFO holds: open both ends without waiting, and fill it.
fn capacity(path: &Path) -> usize {
    let reader = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).expect("open for reading");
    let writer = OpenOptions::new().write(true).open(path).expect("open for writing");
    set_nonblocking(writer.as_raw_fd());
    let mut held = 0;
    loop {
        match write_fd(writer.as_raw_fd(), &[b'x'; 1024]) {
            Ok(n) => held += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(e) => crate::fail(&format!("write: {e}")),
        }
    }
    drop(reader);
    held
}

/// `conduit fifo`.
pub fn fifo() {
    let path = Path::new("hatch");
    let _ = std::fs::remove_file(path);
    if let Err(e) = make_fifo(path) {
        crate::fail(&format!("mkfifo: {e}"));
    }
    let is_fifo = std::fs::metadata(path).map(|m| m.file_type().is_fifo()).unwrap_or(false);
    println!("mkfifo made \"hatch\" in this folder. Is it a FIFO? {}", if is_fifo { "yes" } else { "no" });
    open_without_waiting(path, true);
    open_without_waiting(path, false);
    open_and_wait(path);
    println!("Filled with 1 KiB writes until full, the FIFO held {} bytes.", commas(capacity(path)));
    let _ = std::fs::remove_file(path);
}

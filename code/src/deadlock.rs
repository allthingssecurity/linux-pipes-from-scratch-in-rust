//! Chapter 5: a parent that writes into a child's standard input and reads
//! its standard output. Written one after the other, it hangs: the child
//! cannot write because nobody reads, so it stops reading, so the parent
//! cannot write. A thread, or poll, fixes it.
use crate::commas;
use crate::sys::{
    POLLERR, POLLHUP, POLLIN, POLLOUT, PollFd, kill_now, read_fd, set_nonblocking, wait_ready, write_fd,
};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

/// How much the parent sends through cat.
const SIZE: usize = 1 << 20;

/// cat, with its standard input and output both pipes to this process.
fn start_cat() -> Child {
    Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("cat starts")
}

/// Watch a counter; when it has not moved for 1 s, stop cat. Returns the
/// count at that moment (or the full size, if it never got stuck).
fn watch(written: Arc<AtomicUsize>, cat_pid: u32) -> thread::JoinHandle<usize> {
    thread::spawn(move || {
        let mut last = usize::MAX;
        loop {
            thread::sleep(Duration::from_secs(1));
            let now = written.load(Relaxed);
            if now >= SIZE {
                return now;
            }
            if now == last {
                kill_now(cat_pid);
                return now;
            }
            last = now;
        }
    })
}

/// How far the parent got, in words.
fn how_far(bytes: usize) -> &'static str {
    match bytes {
        b if b >= SIZE => "all of it (not stuck)",
        b if b > 64 << 10 => "more than 64 KiB, less than 1 MiB",
        _ => "64 KiB or less",
    }
}

/// How a process ended, in the words the rest of conduit uses.
fn ended(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exit {code}"),
        None => "killed by a signal".to_string(),
    }
}

/// Write everything, then read: stuck.
fn write_then_read() {
    println!("The parent writes 1 MiB into cat, 1 KiB at a time, and only then reads");
    println!("what cat prints.");
    let mut cat = start_cat();
    let written = Arc::new(AtomicUsize::new(0));
    let watcher = watch(written.clone(), cat.id());
    let mut stdin = cat.stdin.take().expect("cat's stdin");
    let piece = [b'x'; 1024];
    let mut result = Ok(());
    while written.load(Relaxed) < SIZE {
        result = stdin.write_all(&piece);
        if result.is_err() {
            break;
        }
        written.fetch_add(piece.len(), Relaxed);
    }
    let stuck_at = watcher.join().expect("the watching thread");
    if stuck_at >= SIZE {
        println!("  the parent wrote all of it without waiting: not stuck");
    } else {
        println!("  no progress for 1 s: the parent waits in write(), after {}", how_far(stuck_at));
        println!("  conduit stops cat (SIGKILL); the parent's write then ends with:");
    }
    match result {
        Ok(()) => println!("  no error"),
        Err(e) => println!("  \"{e}\""),
    }
    drop(stdin);
    let _ = cat.wait();
}

/// The fix with a thread: one thread writes, the main thread reads.
fn with_thread() {
    println!("Fixed with a thread: a second thread writes while the main thread reads.");
    let mut cat = start_cat();
    let mut stdin = cat.stdin.take().expect("cat's stdin");
    let writer = thread::spawn(move || {
        stdin.write_all(&vec![b'x'; SIZE]).expect("write");
        // stdin is dropped here: cat's input is shut, and cat sees end of file.
    });
    let mut out = Vec::new();
    cat.stdout.take().expect("cat's stdout").read_to_end(&mut out).expect("read");
    writer.join().expect("the writer thread");
    println!("  read back {} bytes; cat: {}", commas(out.len()), ended(cat.wait().expect("cat ends")));
}

/// `conduit deadlock`.
pub fn deadlock() {
    write_then_read();
    println!();
    with_thread();
}

/// `conduit poll`: one thread, one loop. Both pipes are set not to wait;
/// poll waits until cat's input has room or its output has bytes.
pub fn with_poll() {
    println!("Fixed with poll: one loop writes when cat's input has room and reads");
    println!("when cat's output has bytes.");
    let mut cat = start_cat();
    let mut stdin = Some(cat.stdin.take().expect("cat's stdin"));
    let stdout = cat.stdout.take().expect("cat's stdout");
    let (to_cat, from_cat) = (stdin.as_ref().map(|s| s.as_raw_fd()).unwrap_or(-1), stdout.as_raw_fd());
    set_nonblocking(to_cat);
    set_nonblocking(from_cat);
    let data = vec![b'x'; SIZE];
    let mut buffer = vec![0u8; 64 << 10];
    let (mut sent, mut got) = (0, 0);
    loop {
        // While there is more to send, wait on both pipes; then on the output only.
        let mut doors = vec![PollFd { fd: from_cat, events: POLLIN, revents: 0 }];
        if stdin.is_some() {
            doors.push(PollFd { fd: to_cat, events: POLLOUT, revents: 0 });
        }
        wait_ready(&mut doors, -1);
        if doors.len() == 2 && doors[1].revents & (POLLOUT | POLLERR) != 0 {
            match write_fd(to_cat, &data[sent..]) {
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => crate::fail(&format!("write: {e}")),
            }
            if sent == SIZE {
                stdin = None; // shut cat's input: cat sees end of file
            }
        }
        if doors[0].revents & (POLLIN | POLLHUP) != 0 {
            match read_fd(from_cat, &mut buffer) {
                Ok(0) => break, // end of file: cat has finished
                Ok(n) => got += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(e) => crate::fail(&format!("read: {e}")),
            }
        }
    }
    drop(stdout);
    println!(
        "  written {} bytes, read back {}; cat: {}",
        commas(sent),
        commas(got),
        ended(cat.wait().expect("cat ends"))
    );
}

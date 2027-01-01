//! Chapter 9: a pipe used to count: the jobserver of make -j. For -j4,
//! make puts 3 tokens (bytes) into a pipe; one job may always run without
//! a token (make's own). Any other job takes a token before it starts, and
//! puts it back when it ends. So at most 4 jobs run at once.
use crate::sys::{POLLIN, PollFd, bytes_waiting, close_fd, is_open, new_pipe, read_fd, wait_ready, write_fd};
use std::fs::OpenOptions;
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::thread;
use std::time::Duration;

/// What the jobs share: the pipe's two ends, the token make keeps for
/// itself, and counts of the jobs running now and at most.
struct Jobserver {
    read_end: i32,
    write_end: i32,
    own_token_free: AtomicBool,
    running: AtomicUsize,
    most: AtomicUsize,
    /// When set, the next job that took a token from the pipe never puts
    /// it back (as if it crashed).
    lose_one: AtomicBool,
}

/// One job: get a token, work for 0.05 s, give the token back.
fn one_job(server: &Jobserver) {
    let own = server.own_token_free.compare_exchange(true, false, SeqCst, SeqCst).is_ok();
    let mut token = [0u8; 1];
    if !own {
        // Wait in read() until a token is in the pipe.
        read_fd(server.read_end, &mut token).expect("read a token");
    }
    let now = server.running.fetch_add(1, SeqCst) + 1;
    server.most.fetch_max(now, SeqCst);
    thread::sleep(Duration::from_millis(50));
    server.running.fetch_sub(1, SeqCst);
    if own {
        server.own_token_free.store(true, SeqCst);
    } else if !server.lose_one.swap(false, SeqCst) {
        write_fd(server.write_end, &token).expect("give the token back");
    }
}

/// Run `count` jobs, each in a thread of its own, all started at once.
/// Returns how many ran at once at most.
fn run_jobs(server: &Arc<Jobserver>, count: usize) -> usize {
    server.most.store(0, SeqCst);
    let jobs: Vec<_> = (0..count)
        .map(|_| {
            let server = server.clone();
            thread::spawn(move || one_job(&server))
        })
        .collect();
    for j in jobs {
        j.join().expect("a job");
    }
    server.most.load(SeqCst)
}

/// `conduit tokens`.
pub fn tokens() {
    let (read_end, write_end) = new_pipe();
    write_fd(write_end, b"+++").expect("put in the tokens");
    let server = Arc::new(Jobserver {
        read_end,
        write_end,
        own_token_free: AtomicBool::new(true),
        running: AtomicUsize::new(0),
        most: AtomicUsize::new(0),
        lose_one: AtomicBool::new(false),
    });
    println!("A jobserver as make -j4 makes it: a pipe holding 3 tokens (\"+++\"), and one");
    println!("token that make keeps for itself. 8 jobs of 0.05 s each start at once.");
    println!("  jobs running at once, at most: {}", run_jobs(&server, 8));
    println!("  tokens in the pipe at the end: {}", bytes_waiting(read_end));
    println!("Again, but the first job that took a token from the pipe ends without");
    println!("putting it back (it crashed):");
    server.lose_one.store(true, SeqCst);
    println!("  jobs running at once, at most: {}", run_jobs(&server, 8));
    println!("  tokens in the pipe at the end: {}", bytes_waiting(read_end));
    println!("8 more jobs, with the tokens that are left:");
    println!("  jobs running at once, at most: {}", run_jobs(&server, 8));
    close_fd(read_end);
    close_fd(write_end);
}

/// A MAKEFLAGS word as shown: a FIFO's name ends with make's process
/// number, which changes every run; it is shown as NNNN.
fn shown(word: &str) -> String {
    let kept = word.trim_end_matches(|c: char| c.is_ascii_digit());
    if word.contains("fifo:") && kept.len() < word.len() { format!("{kept}NNNN") } else { word.to_string() }
}

/// The jobserver's doors for this job: (read end, write end), or why there are none.
fn jobserver_doors(name: &str) -> Option<(i32, i32, Option<std::fs::File>)> {
    let flags = std::env::var("MAKEFLAGS").unwrap_or_default();
    // make 4.2 and later write --jobserver-auth=; make 3.81 wrote --jobserver-fds=.
    let words: Vec<&str> = flags
        .split_whitespace()
        .filter(|w| w.starts_with("--jobserver-auth=") || w.starts_with("--jobserver-fds="))
        .collect();
    let list: Vec<String> = words.iter().map(|w| shown(w)).collect();
    println!(
        "[{name}] jobserver words in MAKEFLAGS: {}",
        if list.is_empty() { "none".into() } else { list.join(" ") }
    );
    // make may write the word more than once: the last one counts.
    let value = words.last()?.split_once('=')?.1;
    if let Some(path) = value.strip_prefix("fifo:") {
        let fifo = OpenOptions::new().read(true).write(true).open(path);
        let Ok(fifo) = fifo else {
            println!("[{name}] cannot open the named pipe");
            return None;
        };
        println!("[{name}] a named pipe (FIFO): opened it");
        let fd = fifo.as_raw_fd();
        return Some((fd, fd, Some(fifo)));
    }
    let (r, w) = value.split_once(',')?;
    let (r, w): (i32, i32) = (r.parse().ok()?, w.parse().ok()?);
    if r < 0 || w < 0 {
        println!("[{name}] doors {r},{w}: below 0, so the jobserver is off for this job");
        return None;
    }
    if !is_open(r) || !is_open(w) {
        println!("[{name}] doors {r},{w} are not open here: make did not pass them on");
        return None;
    }
    println!("[{name}] a pipe: doors {r} and {w}, both open");
    Some((r, w, None))
}

/// `conduit job NAME`: what a tool run by make -j does, such as cargo or
/// a make inside make: take a token for extra work, and give it back.
pub fn job(name: &str) {
    let Some((read_end, write_end, _fifo)) = jobserver_doors(name) else {
        println!("[{name}] runs one thing at a time, on its own token only");
        return;
    };
    // Wait up to 3 s for a token (poll, as in chapter 5).
    let mut door = [PollFd { fd: read_end, events: POLLIN, revents: 0 }];
    let mut token = [0u8; 1];
    if wait_ready(&mut door, 3000) == 0 || read_fd(read_end, &mut token).ok() != Some(1) {
        println!("[{name}] no token came within 3 s: runs on its own token only");
        return;
    }
    println!("[{name}] took a token {:?}; works 0.1 s with it", token[0] as char);
    thread::sleep(Duration::from_millis(100));
    write_fd(write_end, &token).expect("give the token back");
    println!("[{name}] gave the token back");
}

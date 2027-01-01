//! Chapter 10: when one stage is the slow one, run several copies of it
//! side by side, each on a share of the lines, and put their outputs back
//! together in the original order (the idea behind PaSh).
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::Instant;

/// Lines of input, and rounds of work for each line.
const LINES: usize = 3000;
const ROUNDS: u64 = 100_000;

/// The work for one line: mix its number ROUNDS times (xorshift), so that
/// each line costs the processor some time.
fn mix(line: &str) -> u64 {
    let mut x = line.bytes().fold(88172645463325252u64, |h, b| h.rotate_left(5) ^ b as u64);
    for _ in 0..ROUNDS {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    x
}

/// `conduit work`: for each line in, print the line and its mixed number.
pub fn work() {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("read a line");
        if writeln!(out, "{line} {:016x}", mix(&line)).is_err() {
            return;
        }
    }
}

/// Start one `conduit work`, with pipes to and from it.
fn start_copy() -> Child {
    let me = std::env::current_exe().expect("conduit's own path");
    let child = Command::new(me).arg("work").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
    child.expect("a copy of the stage starts")
}

/// Run `copies` copies of the stage: line k goes to copy k % copies, and
/// the outputs are read back in the same turn. Returns the output and the
/// seconds it took.
fn run(copies: usize) -> (Vec<String>, f64) {
    let start = Instant::now();
    let mut children: Vec<Child> = (0..copies).map(|_| start_copy()).collect();
    let mut inputs: Vec<_> = children.iter_mut().map(|c| c.stdin.take().expect("input")).collect();
    let outputs: Vec<ChildStdout> = children.iter_mut().map(|c| c.stdout.take().expect("output")).collect();
    let feeder = thread::spawn(move || {
        for k in 0..LINES {
            writeln!(inputs[k % copies], "line {k}").expect("send a line");
        }
        // The inputs are dropped here: each copy sees end of file.
    });
    let mut readers: Vec<_> = outputs.into_iter().map(|o| BufReader::new(o).lines()).collect();
    let mut merged = Vec::with_capacity(LINES);
    for k in 0..LINES {
        merged.push(readers[k % copies].next().expect("a line").expect("read a line"));
    }
    feeder.join().expect("the feeder thread");
    for mut child in children {
        child.wait().expect("a copy ends");
    }
    (merged, start.elapsed().as_secs_f64())
}

/// `conduit split`.
pub fn split() {
    const COPIES: usize = 3;
    println!("{} lines through a slow stage (conduit work), which mixes each line's", crate::commas(LINES));
    println!("number {} times. Each way is the best of 3 runs.", crate::commas(ROUNDS as usize));
    let best = |copies| {
        let runs: Vec<(Vec<String>, f64)> = (0..3).map(|_| run(copies)).collect();
        let fastest = runs.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        (runs.into_iter().next().expect("a run").0, fastest)
    };
    let (one_output, one_time) = best(1);
    let (split_output, split_time) = best(COPIES);
    println!("  one copy of the stage: (the yardstick)");
    let speedup = one_time / split_time;
    let words = match speedup {
        s if s < 2.0 => "less than 2 times as fast",
        s if s < 4.0 => "2 to 4 times as fast",
        _ => "over 4 times as fast",
    };
    println!("  {COPIES} copies side by side, lines dealt out in turn: {words}");
    println!(
        "  the two outputs are the same, line for line: {}",
        if one_output == split_output { "yes" } else { "no" }
    );
}

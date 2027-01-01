//! Chapter 10: a pipeline runs at the pace of its slowest stage. Three
//! copies of `conduit step` joined by pipes, against one program that does
//! all three steps for each item.
use std::io::{BufRead, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Items sent through, and how long each step takes for one item.
const ITEMS: usize = 50;
const STEPS_MS: [u64; 3] = [2, 6, 2];

/// `conduit step MS`: copy lines from standard input to standard output,
/// waiting MS milliseconds for each line (the "work" of this stage).
pub fn step(ms: &str) {
    let Ok(ms) = ms.parse::<u64>() else { crate::fail("usage: conduit step MILLISECONDS") };
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("read a line");
        thread::sleep(Duration::from_millis(ms));
        // One line at a time, so the next stage can start on it at once.
        if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
            return; // the next stage has gone
        }
    }
}

/// Start `conduit step MS` for each of the times given, joined by pipes;
/// the first reads from this program, the last writes to it.
fn start_stages(times: &[u64]) -> Vec<Child> {
    let me = std::env::current_exe().expect("conduit's own path");
    let mut stages: Vec<Child> = Vec::new();
    for ms in times {
        let input = match stages.last_mut() {
            Some(before) => Stdio::from(before.stdout.take().expect("the stage's output")),
            None => Stdio::piped(),
        };
        let child =
            Command::new(&me).args(["step", &ms.to_string()]).stdin(input).stdout(Stdio::piped()).spawn();
        stages.push(child.expect("a stage starts"));
    }
    stages
}

/// Send ITEMS lines through stages with these times; return the seconds
/// from the first line sent to the last line out.
fn run(times: &[u64]) -> f64 {
    let mut stages = start_stages(times);
    let mut first_in = stages[0].stdin.take().expect("the first stage's input");
    let last_out = stages.last_mut().expect("a stage").stdout.take().expect("the last stage's output");
    let start = Instant::now();
    let feeder = thread::spawn(move || {
        for item in 1..=ITEMS {
            writeln!(first_in, "item {item}").expect("send an item");
        }
        // first_in is dropped here: end of file for the first stage.
    });
    let count = std::io::BufReader::new(last_out).lines().count();
    let seconds = start.elapsed().as_secs_f64();
    feeder.join().expect("the feeder thread");
    for mut stage in stages {
        stage.wait().expect("a stage ends");
    }
    if count != ITEMS {
        crate::fail(&format!("WRONG: {count} items came out, not {ITEMS}"));
    }
    seconds
}

/// `conduit stages`.
pub fn stages() {
    let [a, b, c] = STEPS_MS;
    println!("{ITEMS} items; three steps take {a}, {b} and {c} ms for each item.");
    let one = run(&[a + b + c]);
    let three = run(&STEPS_MS);
    let slowest = run(&[b]);
    println!("  one program doing all three steps, {} ms an item: (the yardstick)", a + b + c);
    let speedup = one / three;
    let words = match speedup {
        s if s < 1.3 => "less than 1.3 times as fast",
        s if s < 2.0 => "1.3 to 2 times as fast",
        _ => "over 2 times as fast",
    };
    println!("  three programs joined by pipes: {words}");
    let against_slowest = three / slowest;
    let words =
        if against_slowest < 1.2 { "about as long (within 1.2 times)" } else { "over 1.2 times as long" };
    println!("  the slowest step alone, {b} ms an item: the pipeline took {words}");
}

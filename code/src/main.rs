//! conduit: small experiments that show what a pipe is made of, from the
//! pipe() call to the kernel's ring of pages. Each experiment is one
//! command:
//!
//!   conduit NAME
//!
//! Standard library only; the few C functions conduit needs are declared in
//! sys.rs. Every command runs on a Mac and on Linux.
mod atomic;
mod byhand;
mod command;
mod deadlock;
mod eof;
mod fill;
mod sigpipe;
mod sys;
mod tty;

const USAGE: &str = "usage: conduit NAME
  conduit tty         what doors 0, 1 and 2 lead to: a terminal, a pipe, a file
  conduit byhand      seq 100000 | wc -l, built with pipe, fork, dup2 and exec
  conduit command     the same with std::process::Command and std::io::pipe
  conduit fill        how many bytes a pipe holds, and a writer that waits
  conduit eof         end of file, and a write end left open
  conduit hang        a Command kept in a variable keeps a write end open
  conduit sigpipe     what happens when a program writes and nobody reads
  conduit yes [--sigpipe-default | --check-errors]
                      print y for ever, three ways
  conduit atomic      four writers, one pipe: which records get cut
  conduit deadlock    write everything to cat before reading: it hangs
  conduit poll        the same with poll and non-blocking pipes: it does not
";

/// Print a message and stop conduit.
pub fn fail(message: &str) -> ! {
    eprintln!("conduit: {message}");
    std::process::exit(1);
}

/// A count with commas, as people write it: 65536 becomes "65,536".
pub fn commas(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match arg(1) {
        "tty" => tty::tty(),
        "byhand" => byhand::byhand(),
        "command" => command::command(),
        "fill" => fill::fill(),
        "eof" => eof::eof(),
        "hang" => eof::hang(),
        "sigpipe" => sigpipe::sigpipe(),
        "yes" => sigpipe::yes(arg(2)),
        "atomic" => atomic::atomic(),
        "deadlock" => deadlock::deadlock(),
        "poll" => deadlock::with_poll(),
        _ => fail(USAGE.trim_end()),
    }
}

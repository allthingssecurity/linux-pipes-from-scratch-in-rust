//! conduit: small experiments that show what a pipe is made of, from the
//! pipe() call to the kernel's ring of pages. Each experiment is one
//! command:
//!
//!   conduit NAME
//!
//! Standard library only; the few C functions conduit needs are declared in
//! sys.rs. Every command runs on a Mac and on Linux.
mod byhand;
mod command;
mod sys;
mod tty;

const USAGE: &str = "usage: conduit NAME
  conduit tty         what doors 0, 1 and 2 lead to: a terminal, a pipe, a file
  conduit byhand      seq 100000 | wc -l, built with pipe, fork, dup2 and exec
  conduit command     the same with std::process::Command and std::io::pipe
";

/// Print a message and stop conduit.
pub fn fail(message: &str) -> ! {
    eprintln!("conduit: {message}");
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match arg(1) {
        "tty" => tty::tty(),
        "byhand" => byhand::byhand(),
        "command" => command::command(),
        _ => fail(USAGE.trim_end()),
    }
}

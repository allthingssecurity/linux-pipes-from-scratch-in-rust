//! conduit: small experiments that show what a pipe is made of, from the
//! pipe() call to the kernel's ring of pages. Each experiment is one
//! command:
//!
//!   conduit NAME
//!
//! Standard library only; the few C functions conduit needs are declared in
//! sys.rs. Every command runs on a Mac and on Linux, except a few that
//! show what only Linux pipes can do; those say "(Linux)" below.
mod atomic;
mod byhand;
mod command;
mod deadlock;
mod dirty;
mod eof;
mod fifo;
mod fill;
mod ipc;
#[cfg(target_os = "linux")]
mod resize;
mod sigpipe;
#[cfg(target_os = "linux")]
mod slots;
mod speed;
mod split;
mod stages;
mod sys;
mod tokens;
mod tty;
mod zerocopy;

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
  conduit slots       how many writes of each size fit in a pipe (Linux)
  conduit packet      a packet pipe: every write keeps its edges (Linux)
  conduit resize      make a pipe bigger or smaller (Linux)
  conduit speed       how fast bytes move through a pipe, several ways
  conduit tee         tee: copy a pipe's bytes into a second pipe (Linux)
  conduit splice      splice, sendfile and vmsplice (Linux)
  conduit copy        copy standard input to standard output (std::io::copy)
  conduit dirty       Dirty Pipe, in a model of the pipe's ring of slots
  conduit fifo        a named pipe: open, wait, write, read
  conduit tokens      a jobserver: tokens in a pipe, four jobs at most
  conduit job NAME    a job run by make -j: take a token, give it back
  conduit stages      three stages joined by pipes, against one program
  conduit step MS     one stage: copy lines, waiting MS milliseconds for each
  conduit split       a slow stage split into copies that run side by side
  conduit work        one copy of split's slow stage
  conduit ipc         a message there and back: pipe, Unix socket, shared memory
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

/// What a Linux-only command says on a Mac.
#[cfg(not(target_os = "linux"))]
fn linux_only(name: &str) -> ! {
    fail(&format!(
        "{name} shows something only Linux pipes do: on a Mac, ./run {name} runs it in the Linux lab"
    ))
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
        #[cfg(target_os = "linux")]
        "slots" => slots::slots(),
        #[cfg(target_os = "linux")]
        "packet" => slots::packet(),
        #[cfg(target_os = "linux")]
        "resize" => resize::resize(),
        #[cfg(not(target_os = "linux"))]
        "slots" | "packet" | "resize" | "tee" | "splice" => linux_only(arg(1)),
        "speed" => speed::speed(),
        #[cfg(target_os = "linux")]
        "tee" => zerocopy::tee(),
        #[cfg(target_os = "linux")]
        "splice" => zerocopy::splice(),
        "copy" => zerocopy::copy(),
        "dirty" => dirty::dirty(),
        "fifo" => fifo::fifo(),
        "tokens" => tokens::tokens(),
        "job" => tokens::job(arg(2)),
        "stages" => stages::stages(),
        "step" => stages::step(arg(2)),
        "split" => split::split(),
        "work" => split::work(),
        "ipc" => ipc::ipc(),
        _ => fail(USAGE.trim_end()),
    }
}

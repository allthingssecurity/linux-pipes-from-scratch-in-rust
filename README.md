# Linux Pipes from Scratch in Rust

The code of the book by Shashank Mohan Jain. The program is called `conduit`. It starts with `ls | wc -l`, and builds up from there, one chapter at a time, running each step on your own machine:

- how a program tells a terminal from a pipe, and `seq 100000 | wc -l` built by hand with `pipe`, `fork`, `dup2` and `exec`, then with Rust's `Command` and `std::io::pipe`;
- how much a pipe holds, a writer that waits when it is full, and end of file (and the forgotten write end that hangs a program);
- `SIGPIPE` and `EPIPE` when the reader leaves, and why a Rust program piped into `head` panics;
- `PIPE_BUF`: when writes from several processes stay whole, and when they get cut;
- the classic two-pipe deadlock, fixed with a thread and with `poll`;
- inside the Linux pipe: the ring of 16 slots, write merging, packet mode and `F_SETPIPE_SZ`;
- moving bytes without copying them: `vmsplice`, `splice` and `tee`, measured;
- Dirty Pipe (CVE-2022-0847), shown in a small model of the pipe's ring, with the one-line fix;
- named pipes (FIFOs) and the GNU make jobserver, with a Rust job that takes and returns a token;
- how fast a pipeline goes, splitting its slow stage across cores, and a pipe against a Unix socket and a shared-memory ring.

The book is at https://leanpub.com/linuxpipesfromscratchinrust.

conduit is one Rust program using the standard library only, with no crates. The few C functions it needs are declared by hand in `code/src/sys.rs`.

## Start

You need Rust 1.87 or newer and git.

    git clone https://github.com/allthingssecurity/linux-pipes-from-scratch-in-rust.git
    cd linux-pipes-from-scratch-in-rust/code
    git checkout ch01
    ./run              # the demos so far
    ./run tty          # the first demo

The code of each chapter has a tag, from `ch01` to `ch10`. For chapter 4, type `git checkout ch04`.

**On a Mac with Apple silicon**, the demos run as they are, except those of chapter 6 (`slots`, `packet`, `resize`) and `tee` and `splice` in chapter 7, which need Linux. For them, make a small Linux virtual machine with Lima, and `./run` passes the demos to it:

    brew install lima
    limactl start --name conduit --cpus 4 --memory 4 --containerd none --tty=false template:ubuntu-26.04
    ./run setup

**On Linux** (Ubuntu or Debian), run `./run setup` once (it installs a C linker, GNU make, strace and Rust); then every demo runs directly. The Linux numbers in the book are for 4 KiB memory pages, which `./run setup` prints.

Speeds depend on the machine, so conduit prints exact counts where the program decides them, and everything else in words or ranges ("about as long", "2 to 4 times as fast"), never raw times. The same machine prints the same text on every run; your machine may land in a different range.

Tested on: macOS 27 (Apple M4 Pro) and Ubuntu 26.04 (aarch64, Linux 7.0, in Lima).

The code is under the MIT licence.

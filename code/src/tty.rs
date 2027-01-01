//! Chapter 1: a program can ask where each of its doors leads: to a
//! terminal, a pipe, a file or something else. `ls` asks about door 1 and
//! prints columns only for a terminal.
use std::fs::File;
use std::io::IsTerminal;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::FileTypeExt;

/// Where a door (a file descriptor) leads, in plain words.
fn leads_to(door: BorrowedFd) -> &'static str {
    if door.is_terminal() {
        return "a terminal";
    }
    // Ask the kernel about the thing behind the door (fstat), through a
    // second door to the same thing, so that the first stays open.
    let Ok(copy) = door.try_clone_to_owned() else {
        return "nothing (the door is shut)";
    };
    let Ok(about) = File::from(copy).metadata() else {
        return "something the kernel did not describe";
    };
    let kind = about.file_type();
    if kind.is_fifo() {
        "a pipe"
    } else if kind.is_file() {
        "a file"
    } else if kind.is_char_device() {
        "a device that is not a terminal"
    } else if kind.is_socket() {
        "a socket"
    } else {
        "something else"
    }
}

/// `conduit tty`: where doors 0, 1 and 2 lead.
pub fn tty() {
    let doors = [
        ("door 0, standard input: ", std::io::stdin().as_fd().try_clone_to_owned()),
        ("door 1, standard output:", std::io::stdout().as_fd().try_clone_to_owned()),
        ("door 2, standard error: ", std::io::stderr().as_fd().try_clone_to_owned()),
    ];
    for (name, door) in doors {
        let place = match &door {
            Ok(d) => leads_to(d.as_fd()),
            Err(_) => "nothing (the door is shut)",
        };
        println!("{name} {place}");
    }
}

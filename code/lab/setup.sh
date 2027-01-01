#!/usr/bin/env bash
# Install what conduit needs on Linux, on Ubuntu or Debian (the Lima virtual
# machine, or your own Linux machine). Run it as yourself, not as root: it
# asks sudo where it must.
#
# What it changes:
#   - apt packages: build-essential (the C linker Rust needs, and GNU make),
#     curl, and strace (it lists the system calls a program makes)
#   - Rust, the minimal profile, in ~/.rustup and ~/.cargo (from rustup.rs),
#     plus rustfmt and clippy
# It changes no kernel setting.
# To undo: `rustup self uninstall`.
#
# On Fedora the same packages are:
#   sudo dnf install gcc make curl strace
set -e
if ! command -v apt-get >/dev/null; then
    echo "This script knows only apt (Ubuntu, Debian). See the Fedora line at its top."
    exit 1
fi
echo "Installing packages (sudo apt-get) ..."
sudo apt-get update -qq
sudo DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1 apt-get install -y -qq \
    build-essential curl strace >/dev/null
if ! command -v cargo >/dev/null && [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    echo "Installing Rust (rustup, minimal profile) ..."
    curl -sSf https://sh.rustup.rs | sh -s -- -y -q --profile minimal \
        --component rustfmt,clippy >/dev/null
fi
"$HOME/.cargo/bin/rustc" --version
uname -r
echo "Page size: $(getconf PAGESIZE) bytes (the book's Linux numbers are for 4096)"
echo "Ready."

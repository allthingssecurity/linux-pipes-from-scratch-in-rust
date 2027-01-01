# jobs: make -j4 runs one job, conduit job, which finds the jobserver in
# MAKEFLAGS, takes a token and gives it back. GNU make 4.4 and later pass a
# named pipe; older makes, and --jobserver-style=pipe, pass a pipe's doors.
if ! command -v make >/dev/null; then
    say "make is not installed here. On Linux: sudo apt install make (or ./run setup)"
    return
fi
show 'make --version | head -n 1'
show "make -s -j4 -f $CODE/demos/jobs.mk"
if make --help 2>/dev/null | grep -q jobserver-style; then
    show "make -s -j4 --jobserver-style=pipe -f $CODE/demos/jobs.mk"
    show "make -s -j4 --jobserver-style=pipe -f $CODE/demos/jobs.mk marked"
else
    show "make -s -j4 -f $CODE/demos/jobs.mk marked"
    say "this make is older than 4.4: it knows only the pipe style, and no --jobserver-style"
fi

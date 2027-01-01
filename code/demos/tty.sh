# tty: ls prints columns on a screen and one name per line into a pipe,
# because a program can ask where its standard output leads.
# Each command runs in a pretend terminal window (a pseudo-terminal made by
# the `script` command), so the output is what you see when you type it.
onscreen() {
    echo "\$ $*"
    if [ "$(uname -s)" = Darwin ]; then
        # macOS's script echoes ^D and two backspaces when its input ends.
        script -q /dev/null bash -c "$*" </dev/null 2>&1 | tr -d '\r' | sed $'s/\\^D\b\b//g' | expand
    else
        script -q -e -c "$*" /dev/null </dev/null 2>&1 | tr -d '\r' | expand
    fi
}
export COLUMNS=60 # the same width of window everywhere
quietly 'rm -rf fruit && mkdir fruit && touch fruit/apple fruit/banana fruit/cherry fruit/date fruit/fig fruit/grape'
say "typed in a terminal window:"
onscreen 'ls fruit'
onscreen 'ls fruit | cat'
onscreen 'ls fruit | wc -l'
onscreen 'conduit tty'
onscreen 'conduit tty | cat'
onscreen 'echo hello | conduit tty'
onscreen 'conduit tty > where.txt; cat where.txt'

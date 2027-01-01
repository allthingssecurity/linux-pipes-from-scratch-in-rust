# splice: pages moved, not bytes copied (Linux). Then strace shows which
# system calls move the bytes, in std::io::copy and in this system's cat.
show 'conduit splice'
if ! command -v strace >/dev/null; then
    say "strace is not installed here. Install it with: sudo apt install strace"
    return
fi
quietly 'seq 100000 > numbers.txt'
say "strace writes the calls a program makes into calls.txt. conduit copy is std::io::copy:"
show 'cat numbers.txt | strace -o calls.txt -e trace=read,write,splice conduit copy | wc -l'
say "the calls on doors 0 and 1 (standard input and output), each name once:"
show "grep -E '^[a-z]+\((0|1),' calls.txt | cut -d'(' -f1 | sort -u"
say "the first of them, without what it returned:"
show "grep -m 1 -E '^[a-z]+\((0|1),' calls.txt | sed 's/ *=.*//'"
say "this system's cat:"
show 'readlink -f "$(command -v cat)"'
show 'strace -o calls.txt -e trace=pipe2,fcntl,splice cat numbers.txt | wc -l'
show "grep -v F_GETFD calls.txt | grep -v '^+++'"

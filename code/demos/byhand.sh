# byhand: seq 100000 | wc -l, first from the shell, then built by hand with
# pipe, fork, dup2 and exec.
show 'seq 100000 | wc -l'
show 'conduit byhand'

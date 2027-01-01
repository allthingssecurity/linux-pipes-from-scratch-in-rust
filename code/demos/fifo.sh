# fifo: a named pipe: a name in a folder, and open() that waits.
quietly 'rm -f hatch'
show 'mkfifo hatch && ls -l hatch | cut -c 1'
show '(echo "hello through a named pipe" > hatch &); cat hatch'
quietly 'rm -f hatch'
show 'conduit fifo'

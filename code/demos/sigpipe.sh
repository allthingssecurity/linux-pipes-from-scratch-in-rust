# sigpipe: yes | head stops at once: SIGPIPE. Then the same with Rust.
show 'yes | head -n 2; echo "exit codes: ${PIPESTATUS[*]}"'
show 'conduit sigpipe'
show 'conduit yes | head -n 2; echo "exit codes: ${PIPESTATUS[*]}"'
show 'conduit yes --sigpipe-default | head -n 2; echo "exit codes: ${PIPESTATUS[*]}"'
show 'conduit yes --check-errors | head -n 2; echo "exit codes: ${PIPESTATUS[*]}"'

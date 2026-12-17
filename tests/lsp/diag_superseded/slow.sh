#!/bin/sh
# The first check takes 20 s, so the second save supersedes it.
if [ ! -e first-done ]; then
  : > first-done
  exec sleep 20
fi
exec "$REAL_RUSTYSWIFTC" "$@"

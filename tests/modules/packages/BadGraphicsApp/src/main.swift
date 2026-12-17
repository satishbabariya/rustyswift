import Graphics

// An internal nested type of a library is not visible here (#295).
// error-at: main.swift:6
// error: 'Cache' is inaccessible due to 'internal' protection level
let k = Canvas.Cache(hits: 1)
print(k.hits)

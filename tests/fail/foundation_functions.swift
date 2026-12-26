// error: `exit` comes from Foundation (or Glibc), which rustyswift does not include; use Rust's `std.process.exit(code)`
// error: `arc4random_uniform` comes from Foundation (or Glibc)
let n = Int(arc4random_uniform(6))
if n > 9 { exit(1) }

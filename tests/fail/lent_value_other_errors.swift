// A value rustc wants borrowed is lent, and the program is checked again: the other errors are
// reported once, and the lent calls report none (#427)
import std.path.PathBuf
import std.collections.HashSet
let dir = PathBuf.from("/tmp")
var seen: HashSet<PathBuf> = HashSet.new()
print(seen.contains(dir))
let bytes: [UInt8] = [104]
print(String.from_utf8_lossy(bytes))
let ints = [1, 2]
print(std.str.from_utf8(ints))
let n: Int = dir
// error: expected `Int`, found `PathBuf`
// error: expected `borrowing [UInt8]`, found `[Int]`
// not-error: pass `borrow
// not-error: 7 | print(seen
// not-error: 9 | print(String

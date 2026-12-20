// A value of a Rust type has Rust's methods, called with parentheses, so a member read without
// them is a public field (`out.status`, `out.stdout` of a `std.process.Output`). `try` on a chain
// that starts with a Rust constructor (`Command.new(p).arg(a).output()`) unwraps the call that
// fails, not the constructor. `Reverse(x)` builds std's tuple struct; `Duration.ZERO` and
// `Instant.now()` are values of their types, so `max` is Rust's `Ord::max`.
import std.cmp.Reverse
import std.collections.BinaryHeap
import std.process.Command
import std.process.Output
import std.time.Duration
import std.time.Instant

let out: Output = try Command.new("echo").arg("hello").arg("world").output()
print(out.status.success(), String.from_utf8_lossy(borrow out.stdout).trim_end(), out.stderr.len())

var heap = BinaryHeap<Reverse<Int>>()
for n in [5, 1, 4] {
    heap.push(Reverse(n))
}
print(heap.pop().unwrap().0, heap.len())

let start = Instant.now()
var longest = Duration.ZERO
for ms in [3, 9, 2] {
    longest = longest.max(Duration.from_millis(UInt64(ms)))
}
print(longest.as_millis(), start.elapsed() < Duration.from_secs(60))

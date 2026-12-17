// `UInt` is Rust's `usize` (word-sized, as in Swift); `UInt64` is `u64`; a literal passed to a
// Rust function or method takes the parameter's type (#440)
let xs = [1, 2, 3, 4, 5]
let k = 2
print(xs.chunks(UInt(k)).count())
print(xs.chunks(2).count())
let (tx, rx) = std.sync.mpsc.sync_channel<Int>(4)
tx.send(1).unwrap()
print(rx.recv().unwrap())
let n: UInt = 3
let m: UInt64 = 4
print(type(of: n), type(of: m), UInt.max > 0, xs.len() == n)
var q = std.collections.VecDeque<Int>.with_capacity(8)
q.push_back(1)
print(q.capacity() >= 8)
print(std.cmp.max(1, 7))
let idx: UInt = 1
print(xs[Int(idx)], UInt64.max, UInt.max == UInt(UInt64.max))
var total: UInt = 0
for i in 0..<xs.len() { total += i }
print(total, UInt.random(in: 0..<10) < 10)
std.process.exit(0)

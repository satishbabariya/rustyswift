// trap: global variable 'hits' used from a thread other than the main thread
// Globals belong to the main thread: another thread using one traps.

var hits = 0

func hit() { hits += 1 }

hit()
print(hits)
let t = std.thread.spawn { hit() }
t.join().unwrap()
print("unreachable")

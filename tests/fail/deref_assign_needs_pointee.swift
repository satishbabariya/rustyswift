// error: `MutexGuard<Int>` refers to a value: assign to the value through `.pointee` (`guard_.pointee +=
// not-error: `*`
let counter = std.sync.Mutex.new(0)
var guard_ = counter.lock().unwrap()
guard_ += 1

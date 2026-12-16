// error: 'consume' can only be applied to a local binding ('let', 'var', or parameter)
// A global (#220) cannot be consumed, as in Swift.
var names = ["ann"]
func count() -> Int { names.count }
let taken = consume names
print(taken, count())

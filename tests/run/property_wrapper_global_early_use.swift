// trap: global variable '_late' used before its declaration ran
// A wrapped global of main.swift follows the rules of globals: a function that uses it before
// its declaration ran traps.
@propertyWrapper
struct Box<T> {
    var wrappedValue: T
}
func early() -> Int { late }
print("before")
print(early())
@Box var late = 1

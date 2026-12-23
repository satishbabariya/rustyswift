// error: stored property 'counter' of 'Sendable'-conforming class 'Holder' has non-Sendable type 'Counter'
// error: class 'Counter' does not conform to the 'Sendable' protocol
// error: stored property 'counters' of 'Sendable'-conforming class 'Holder' contains non-Sendable type 'Counter'
// error: stored property 'callback' of 'Sendable'-conforming class 'Holder' has non-Sendable type '() -> Int'
// error: a function type must be marked '@Sendable' to conform to 'Sendable'
// error: stored property 'wrapper' of 'Sendable'-conforming class 'Holder' has non-Sendable type 'Wrapper'
// error: consider making struct 'Wrapper' conform to the 'Sendable' protocol
// error: stored property 'drawable' of 'Sendable'-conforming class 'Holder' has non-Sendable type 'any Drawable'
// error: protocol 'Drawable' does not conform to the 'Sendable' protocol
// error: stored property 'value' of 'Sendable'-conforming generic class 'Cell' has non-Sendable type 'T'
// error: consider making generic parameter 'T' conform to the 'Sendable' protocol
// not-error: 'name'
// not-error: 'task'
// not-error: 'shape'
// not-error: 'point'
final class Counter { var n = 0 }
protocol Drawable {}
protocol Shape: Sendable {}
struct Wrapper { let counter: Counter }
struct Point { var x: Int; var y: Int }
final class Holder: Sendable {
    let name: String
    let counter: Counter
    let counters: [Counter]
    let callback: () -> Int
    let task: @Sendable () -> Int
    let wrapper: Wrapper
    let drawable: any Drawable
    let shape: any Shape
    let point: Point?
    init(counter: Counter, drawable: any Drawable, shape: any Shape) {
        name = ""
        self.counter = counter
        counters = []
        callback = { 1 }
        task = { 2 }
        wrapper = Wrapper(counter: counter)
        self.drawable = drawable
        self.shape = shape
        point = nil
    }
}
final class Cell<T>: Sendable {
    let value: T
    init(value: T) { self.value = value }
}

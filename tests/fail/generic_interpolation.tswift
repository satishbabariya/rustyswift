// error: cannot print or interpolate a value of type `T`
// error: `T: CustomStringConvertible`
// not-error: Describe
// not-error: SwiftDescription
// not-error: Debug
// (a protocol requirement's implementation cannot take the implied bound, #233)
protocol Shows { func show() }
struct Box<T>: Shows {
    var value: T
    func show() {
        print("\(value)")
    }
}
Box(value: 1).show()

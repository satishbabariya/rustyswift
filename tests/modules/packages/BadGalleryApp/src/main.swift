import Gallery

// error-at: main.swift:7
// error: overriding non-open class method outside of its defining module
class Square: Shape {
    override class func name() -> String { "square" }
    override class func describe() -> String { "a square" }
}

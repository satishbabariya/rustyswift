// error: cannot override static method
// error: cannot override static property
// error: class method overrides a 'final' class method
// error: class property overrides a 'final' class property
// error: overriding declaration requires an 'override' keyword
// error: overriding the generic `class func` `pick(_:)` is not supported in rustyswift yet
// error: cannot override static method
// not-error: rustyswift has no metatypes
// Overriding type members: `static` is `final class`, as in Swift.
class Base {
    static func s() {}
    static var v: Int { 1 }
    final class func f() {}
    final class var p: Int { 1 }
    class func g() {}
    class func pick<T>(_ t: T) -> T { t }
    class func h() {}
}
class Sub: Base {
    override static func s() {}
    override static var v: Int { 2 }
    override class func f() {}
    override class var p: Int { 2 }
    class func g() {}
    override class func pick<T>(_ t: T) -> T { t }
    // `override static` overrides and is final from here on
    override static func h() {}
}
class Leaf: Sub {
    override class func h() {}
}

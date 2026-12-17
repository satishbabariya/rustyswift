// error: type 'A' does not conform to protocol 'Equatable'
// error: type 'H' does not conform to protocol 'Hashable'
// error: type 'Sub' does not conform to protocol 'Hashable'
// error: an `==` on class 'M' must compare two values of 'M' in rustyswift
class A: Equatable {
    let n = 1
    init() {}
}
final class H: Hashable {
    init() {}
    static func == (l: H, r: H) -> Bool { true }
}
final class M {
    init() {}
    static func == (l: M, r: Int) -> Bool { true }
}
class Base { init() {} }
final class Sub: Base, Hashable {
    static func == (l: Sub, r: Sub) -> Bool { true }
}

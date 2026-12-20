// error: '@unchecked Sendable' class 'Base' with a superclass or subclasses is not supported yet
// error: a 'weak' stored property of '@unchecked Sendable' class 'Node' is not supported yet
// not-error: 'Plain'
// not-error: non-final class 'Sub'
// An `@unchecked Sendable` class is an `Arc` whose `var`s trap on overlapping accesses (stage 6
// of the multi-threaded concurrency proposal). A class hierarchy's objects are `Rc`s, and weak
// references to such a class are not supported yet. (swiftc accepts both.)
class Base: @unchecked Sendable { var a = 1 }
class Sub: Base { var b = 2 }

final class Node: @unchecked Sendable {
    weak var parent: Node?
}

final class Plain: @unchecked Sendable { var n = 0 }
print(Plain().n)

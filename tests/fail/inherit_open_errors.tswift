// error: superclass 'Base' of open class 'Sub' must be open
// error: only classes and overridable class members can be declared 'open'; use 'public'
// error: 'let' properties are implicitly 'final'; use 'public' instead of 'open'
// not-error: E0
// Swift's rules for `open` (#346, step 6).
public class Base {}
open class Sub: Base {}

open struct S {
    open func f() {}
}

open func g() {}

open class C {
    open let x = 1
    open static func make() {}
    open final func h() {}
    open init() {}
}

final open class D {}

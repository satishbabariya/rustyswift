// Robustness (#346, step 8): Equatable and Hashable across a hierarchy, open and final members.
open class Base { open func f() {} }
public class Mid: Base { override public func f() { super.f(); } }
final class Leaf: Mid { override func f() {}; }
class Eq: Equatable { static func == (a: Eq, b: Eq) -> Bool { true } }
class Eq2: Eq { static func == (a: Eq2, b: Eq2) -> Bool { false } }
class Hs: Eq, Hashable { func hash(into h: inout Hasher) {} }
let s: Set<Hs> = [Hs(), Hs()]
print(Eq() == Eq2(), Hs() == Hs(), s.count)

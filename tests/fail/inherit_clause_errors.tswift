// Swift's errors for inheritance clauses, reported before lowering (class inheritance, step 1).
// error: superclass 'Base' must appear first in the inheritance clause
// error: multiple inheritance from classes 'Base' and 'Other'
// error: inheritance from a final class 'Sealed'
// error: 'Loop1' inherits from itself
// error: non-class type 'S' cannot inherit from class 'Base'
// error: non-class type 'E' cannot inherit from class 'Base'
// error: actor types do not support inheritance
// not-error: class inheritance is not supported
protocol P {}
class Base { init() {} }
class Other { init() {} }
final class Sealed { init() {} }
class A: P, Base {}
class B: Base, Other {}
class C: Sealed {}
class Loop1: Loop2 {}
class Loop2: Loop1 {}
struct S: Base {}
enum E: Base { case a }
actor Act: Base {}

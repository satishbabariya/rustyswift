# Casts to `Self` and to a type parameter

In a class's method, `x as? Self` succeeds when `x` is an object of `self`'s dynamic class or a
subclass of it. rustyswift lowered `Self` there as the class that declares the method, so in
`Base.parent() -> Self? { up as? Self }` a `Sub` receiver accepted any `Base`. A generic
`x as? T` with a class for `T` was also a plain `Any` downcast, which fails for an object of a
subclass, and a protocol extension's `x as? Self` was not supported.

## The class's kind

`Class::ts_kind()` names the type an object must cast to for "is of this class or a subclass":
`TypeId::of::<Self>()` by default, and, generated for a class with subclasses,
`TypeId::of::<dyn X__Class>()`, its dispatch trait. `ClassObject::ts_kind_id(&self)` gives the
kind of an object's dynamic class, and `ts_is_kind(object, kind)` checks it: the object's own
type id, or `ts_cast(kind)`, which casts to the dispatch traits of the object's class and its
ancestors.

`x as? Self` in a non-static method of a class with subclasses (`class_self_cast` in
`lower/class.rs`) is the cast to the declaring class, then
`.filter(|o| ts_is_kind(o, ClassObject::ts_kind_id(&self)))`. `is Self` tests the result, and
`as! Self` unwraps it with Swift's message. A final class or one without subclasses keeps the
plain cast: its `Self` is the class.

## Type parameters and protocol extensions

A cast to a type parameter `T` (and to `Self` in a protocol extension, where `Self` is a type
parameter) goes through `ts_any_cast::<T>(value: &dyn Any, object: Option<Rc<dyn
ClassObject>>)`, a specialization trait (`TsAnyCast`). Its default is a downcast and a clone; for
`Rc<U>` with `U: ?Sized + ClassObject` it converts the object with `TsSelfHandle::ts_from_object`,
which follows the class's casts, so an object of a subclass casts to its superclass's `T`. The
object comes from the subject: an `Any`'s object, `ts_object_of(&value)` for a generic or
concrete value (`None` unless it is a class object), or a class existential's `__ts_object()`.

A protocol extension's method that casts to `Self` needs `Self: Sized + Clone + 'static`, which
`member_into_inner` adds as it does for methods that use `Self` as a value.

All new runtime code is generic or `#[inline]`, and adds no statics.

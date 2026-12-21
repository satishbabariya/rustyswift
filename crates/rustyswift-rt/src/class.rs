//! Classes: Swift reference types on `Rc` (see `docs/design/classes.md`).
//!
//! A Swift `class C` lowers to a storage struct `C` plus the handle type
//! `::std::rc::Rc<C>`, which is the Swift type `C`:
//!
//! ```text
//! class Counter {                      pub struct Counter {
//!     let name: String                     __rustyswift_self: ::rustyswift_rt::SelfRef<Counter>,
//!     var value = 0                        name: String,
//! }                                        value: ::rustyswift_rt::Field<i64>,
//!                                      }
//!                                      impl ::rustyswift_rt::Class for Counter {
//!                                          const NAME: &'static str = "main.Counter";
//!                                      }
//! ```
//!
//! * A `var` stored property is a [`Field`]: a cell with **per-property dynamic
//!   exclusivity**, as Swift enforces for class properties. Each access is short
//!   (`get`/`set`), or lasts exactly as long as Swift's formal access
//!   (`read`/`modify`). No borrow is ever held across a method body, so calls back
//!   into the same object work. Overlapping accesses trap with Swift's message,
//!   naming the class and the property.
//! * A `let` stored property is a plain field. It is immutable after `init`.
//! * [`SelfRef`] is a weak pointer to the object itself. Methods take `&self`
//!   (the storage), and `self` used as a value becomes `self.__rustyswift_self.get()`.
//! * `weak var` → `Field<WeakRef<C>>`, `unowned let` → [`Unowned<C>`].
//! * Identity: [`ts_identical`] (`===`) and [`ObjectIdentifier`].
//! * Printing: [`Class::NAME`] (`module.Class`) or the class's own
//!   `description`, through [`crate::SwiftDescription`] on `Rc<T>`.

use std::any::Any;
use std::cell::{Ref, RefCell, RefMut};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use crate::describe::SwiftDescription;

// ───────────────────────────────────────────────────────────── class metadata

/// Implemented by the storage struct of every rustyswift class (generated).
pub trait Class: 'static {
    /// The Swift-qualified class name, `module.Class`: what `print(obj)` shows by default.
    const NAME: &'static str;

    /// What `print(obj)` and `"\(obj)"` show. Generated as an override when the class
    /// conforms to `CustomStringConvertible` (`self.description()`), or when it is
    /// generic (`module.Box<Swift.Int>`, see [`swift_type_name`]).
    fn ts_description(&self) -> String {
        Self::NAME.to_string()
    }

    /// `self` as the dispatch trait object of one of its classes, boxed (`Rc<dyn Dog__Class>`
    /// in a `Box<dyn Any>`), when `target` is that trait object's `TypeId`; see
    /// [`ts_downcast_dyn`]. Generated for each class of a hierarchy, with one test per class
    /// with subclasses among its own class and superclasses.
    fn ts_cast(self: Rc<Self>, _target: std::any::TypeId) -> Option<Box<dyn Any>>
    where
        Self: Sized,
    {
        None
    }

    /// The `TypeId` that stands for the class and its subclasses: its dispatch trait object's
    /// (`dyn Dog__Class`) for a class with subclasses (generated), its own otherwise. See
    /// [`ts_is_kind`].
    #[inline]
    fn ts_kind() -> std::any::TypeId
    where
        Self: Sized,
    {
        std::any::TypeId::of::<Self>()
    }
}

/// The metatype object of a class whose hierarchy has overridable type members (`class func`,
/// `class var`, `required init`): every class `C` of the hierarchy has a unit struct `C__Type`
/// that implements the hierarchy's metatype traits (`trait C__Meta`), whose methods are the
/// type members, dispatched on the class the value stands for.
pub trait ClassMeta: 'static {
    /// [`Class::NAME`] of the class this metatype stands for.
    fn ts_class_name(&self) -> &'static str;
}

/// A Swift metatype value of such a class (`Base.Type`, `Sub.self`, `type(of: obj)`):
/// `ClassType<dyn Base__Meta>`. It coerces like the reference it holds
/// (`ClassType<Sub__Type>` to `ClassType<dyn Base__Meta>`), and calls on it dispatch through the
/// trait object (`t.0.make()`).
pub struct ClassType<M: ?Sized + 'static>(pub &'static M);

impl<M: ?Sized> Clone for ClassType<M> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<M: ?Sized> Copy for ClassType<M> {}
impl<M: ?Sized + std::marker::Unsize<N>, N: ?Sized> std::ops::CoerceUnsized<ClassType<N>> for ClassType<M> {}
impl<M: ?Sized> std::ops::Deref for ClassType<M> {
    type Target = M;
    fn deref(&self) -> &M {
        self.0
    }
}
impl<M: ?Sized + ClassMeta, N: ?Sized + ClassMeta> PartialEq<ClassType<N>> for ClassType<M> {
    fn eq(&self, other: &ClassType<N>) -> bool {
        self.0.ts_class_name() == other.0.ts_class_name()
    }
}
impl<M: ?Sized + ClassMeta> std::fmt::Debug for ClassType<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.ts_class_name())
    }
}
impl<M: ?Sized + ClassMeta> crate::SwiftDescription for ClassType<M> {
    fn description(&self) -> String {
        let n = self.0.ts_class_name();
        n.split_once('.').map_or(n, |(_, name)| name).to_string()
    }
    fn debugDescription(&self) -> String {
        self.0.ts_class_name().to_string()
    }
}

/// The dyn-compatible view of a class object: every [`Class`] implements it.
///
/// `AnyObject` used as a type is `Rc<dyn ClassObject>`. A class-constrained protocol
/// (`protocol P: AnyObject`) lowers to `trait P: ::rustyswift_rt::ClassObject`, so `Rc<dyn P>`
/// can be printed, compared by identity and downcast.
pub trait ClassObject: Any {
    /// [`Class::NAME`] of the dynamic class.
    fn ts_class_name(&self) -> &'static str;
    /// [`Class::ts_description`] of the dynamic class.
    fn ts_object_description(&self) -> String;
    /// Upcast for downcasting (`as?`, `is`); see [`ts_downcast`].
    fn ts_as_any(self: Rc<Self>) -> Rc<dyn Any>;
    /// [`Class::ts_cast`] of the dynamic class.
    fn ts_cast(self: Rc<Self>, target: std::any::TypeId) -> Option<Box<dyn Any>>;
    /// The `TypeId` of the dynamic class's storage (for [`ts_downcast_arc`]).
    fn ts_object_type_id(&self) -> std::any::TypeId;
    /// [`Class::ts_kind`] of the dynamic class.
    fn ts_kind_id(&self) -> std::any::TypeId;
    /// The object's address, its identity (`===`, `ObjectIdentifier`): its own, or for a
    /// [`SharedObject`], the `Sendable` object it holds.
    fn ts_addr(&self) -> *const () {
        self as *const Self as *const ()
    }
    /// For a [`SharedObject`]: how a weak reference to it reaches the `Sendable` object.
    fn ts_shared_weak(&self) -> Option<Rc<dyn SharedRevive>> {
        None
    }
}

impl<T: Class> ClassObject for T {
    fn ts_class_name(&self) -> &'static str {
        T::NAME
    }
    fn ts_object_description(&self) -> String {
        self.ts_description()
    }
    fn ts_as_any(self: Rc<Self>) -> Rc<dyn Any> {
        self
    }
    fn ts_cast(self: Rc<Self>, target: std::any::TypeId) -> Option<Box<dyn Any>> {
        Class::ts_cast(self, target)
    }
    fn ts_object_type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<T>()
    }
    #[inline]
    fn ts_kind_id(&self) -> std::any::TypeId {
        T::ts_kind()
    }
}

/// A class reference is itself a class object, so a blanket impl of a class-constrained
/// protocol for `Rc<T>` (which makes `T: P` generics accept class references) satisfies the
/// `ClassObject` supertrait. Everything forwards to the object.
impl<T: ?Sized + ClassObject> ClassObject for Rc<T> {
    fn ts_class_name(&self) -> &'static str {
        (**self).ts_class_name()
    }
    fn ts_object_description(&self) -> String {
        (**self).ts_object_description()
    }
    fn ts_as_any(self: Rc<Self>) -> Rc<dyn Any> {
        Rc::clone(&*self).ts_as_any()
    }
    fn ts_cast(self: Rc<Self>, target: std::any::TypeId) -> Option<Box<dyn Any>> {
        ClassObject::ts_cast(Rc::clone(&*self), target)
    }
    fn ts_object_type_id(&self) -> std::any::TypeId {
        (**self).ts_object_type_id()
    }
    fn ts_kind_id(&self) -> std::any::TypeId {
        (**self).ts_kind_id()
    }
    fn ts_addr(&self) -> *const () {
        (**self).ts_addr()
    }
    fn ts_shared_weak(&self) -> Option<Rc<dyn SharedRevive>> {
        (**self).ts_shared_weak()
    }
}

/// A `Sendable` class reference (or an `any P` of a class-constrained protocol that refines
/// `Sendable`, `Arc<dyn P>`) is a class object too, for the blanket impl of a class-constrained
/// protocol for `Arc<T>`. It is never inside an `Rc<dyn ClassObject>`, so the `Rc` conversions
/// only describe the reference itself.
impl<T: ?Sized + ClassObject> ClassObject for Arc<T> {
    fn ts_class_name(&self) -> &'static str {
        (**self).ts_class_name()
    }
    fn ts_object_description(&self) -> String {
        (**self).ts_object_description()
    }
    fn ts_as_any(self: Rc<Self>) -> Rc<dyn Any> {
        self
    }
    fn ts_cast(self: Rc<Self>, _target: std::any::TypeId) -> Option<Box<dyn Any>> {
        None
    }
    fn ts_object_type_id(&self) -> std::any::TypeId {
        (**self).ts_object_type_id()
    }
    fn ts_kind_id(&self) -> std::any::TypeId {
        (**self).ts_kind_id()
    }
    fn ts_addr(&self) -> *const () {
        (**self).ts_addr()
    }
}

/// A `Sendable` class object (an `Arc`) where an `Rc` of a class object is expected: as
/// `AnyObject` (`Rc<dyn ClassObject>`), as an `any P` of a class-constrained protocol that does
/// not refine `Sendable` (`Rc<dyn P>`, through the blanket `impl P for SharedObject<__T>`), or
/// thrown (`ClassError`). It is the object for everything Swift can observe: its identity is the
/// `Sendable` object's ([`ClassObject::ts_addr`]), it prints as it, `as?` finds it
/// ([`ts_downcast_shared`]), and a weak reference to it follows the `Sendable` object, not this
/// wrapper ([`ClassObject::ts_shared_weak`]).
///
/// ```text
/// let o: AnyObject = token      →  (::rustyswift_rt::ts_share(token) as Rc<dyn ClassObject>)
/// ```
pub struct SharedObject<T: ?Sized>(pub Arc<T>);

impl<T: ?Sized> std::ops::Deref for SharedObject<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}
impl<T: ?Sized> fmt::Debug for SharedObject<T>
where
    Arc<T>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// `x as AnyObject` (or as `any P`, or thrown) for a `Sendable` class object `x`.
pub fn ts_share<T>(object: Arc<T>) -> Rc<SharedObject<T>> {
    Rc::new(SharedObject(object))
}

impl<T: ?Sized + ClassObject> ClassObject for SharedObject<T> {
    fn ts_class_name(&self) -> &'static str {
        (*self.0).ts_class_name()
    }
    fn ts_object_description(&self) -> String {
        (*self.0).ts_object_description()
    }
    fn ts_as_any(self: Rc<Self>) -> Rc<dyn Any> {
        self
    }
    fn ts_cast(self: Rc<Self>, target: std::any::TypeId) -> Option<Box<dyn Any>> {
        (target == std::any::TypeId::of::<Arc<T>>()).then(|| Box::new(Arc::clone(&self.0)) as Box<dyn Any>)
    }
    fn ts_object_type_id(&self) -> std::any::TypeId {
        (*self.0).ts_object_type_id()
    }
    fn ts_kind_id(&self) -> std::any::TypeId {
        (*self.0).ts_kind_id()
    }
    fn ts_addr(&self) -> *const () {
        Arc::as_ptr(&self.0) as *const ()
    }
    fn ts_shared_weak(&self) -> Option<Rc<dyn SharedRevive>> {
        Some(Rc::new(Arc::downgrade(&self.0)))
    }
}

/// A weak reference to a `Sendable` object held in a [`SharedObject`]: it makes a new wrapper
/// while the object is alive.
pub trait SharedRevive {
    /// `Rc::into_raw` of a new `Rc<SharedObject<T>>`, or `None` once the object is gone.
    fn ts_revive(&self) -> Option<*const ()>;
    /// The object's address.
    fn ts_revive_addr(&self) -> *const ();
}
impl<T: ?Sized + 'static> SharedRevive for std::sync::Weak<T> {
    fn ts_revive(&self) -> Option<*const ()> {
        self.upgrade().map(|a| Rc::into_raw(Rc::new(SharedObject(a))) as *const ())
    }
    fn ts_revive_addr(&self) -> *const () {
        self.as_ptr() as *const ()
    }
}

/// `x as? Self` / `x is Self` in a method of a class with subclasses: whether the object `object`
/// is of the class `kind` stands for ([`ClassObject::ts_kind_id`] of the receiver), or of one of
/// its subclasses.
#[inline]
pub fn ts_is_kind<U: ?Sized + ClassObject>(object: &Rc<U>, kind: std::any::TypeId) -> bool {
    (**object).ts_object_type_id() == kind || ClassObject::ts_cast(Rc::clone(object), kind).is_some()
}

/// `x as? C` / `x is C` for a `Sendable` class `C` and an `AnyObject` or class-constrained
/// existential `x` (an `Rc<dyn …>` holding a [`SharedObject`]).
pub fn ts_downcast_shared<T: 'static, U: ?Sized + ClassObject>(object: &Rc<U>) -> Option<Arc<T>> {
    Rc::clone(object).ts_as_any().downcast::<SharedObject<T>>().ok().map(|w| Arc::clone(&w.0))
}

/// [`ts_downcast_shared`] of the class object an `any Error` holds ([`ts_error_object`]).
pub fn ts_downcast_shared_object<T: 'static>(object: Option<Rc<dyn ClassObject>>) -> Option<Arc<T>> {
    object.and_then(|o| ts_downcast_shared::<T, dyn ClassObject>(&o))
}

/// `x as? C` / `x is C` for a `Sendable` class `C` and an `x` of a class-constrained protocol
/// that refines `Sendable` (`Arc<dyn P>`): `::rustyswift_rt::ts_downcast_arc::<C, _>(&x)`.
pub fn ts_downcast_arc<T: Class, U: ?Sized + ClassObject>(object: &Arc<U>) -> Option<Arc<T>> {
    if (**object).ts_object_type_id() != std::any::TypeId::of::<T>() {
        return None;
    }
    let raw = Arc::into_raw(Arc::clone(object)) as *const T;
    // SAFETY: the object's dynamic type is `T` (checked above), so the allocation is an
    // `Arc<T>`'s, which `Arc<U>` was unsized from.
    Some(unsafe { Arc::from_raw(raw) })
}

/// Allocates a class object: the lowering of the point in an `init` where every stored
/// property has been set (the end of Swift's phase 1).
///
/// ```text
/// ::rustyswift_rt::alloc(|__this| Counter { __rustyswift_self: __this, name: __self_name,
///                                       value: ::rustyswift_rt::Field::new(__self_value) })
/// ```
///
/// The storage cannot see its own `Rc` until `alloc` returns, which matches Swift: `self`
/// cannot escape before phase 2.
pub fn alloc<T>(build: impl FnOnce(SelfRef<T>) -> T) -> Rc<T> {
    Rc::new_cyclic(|w| build(SelfRef(w.clone())))
}

/// Allocates a `Sendable` class object (`Arc`); see `docs/design/classes.md` §17. A Sendable
/// class has only `let` properties, so it needs no [`Field`]; its self pointer is a
/// [`SendableSelfRef`], so `self` can be used as a value as in any class.
///
/// ```text
/// ::rustyswift_rt::alloc_sendable(|__this| Point { __rustyswift_self: __this, x: __self_x })
/// ```
pub fn alloc_sendable<T>(build: impl FnOnce(SendableSelfRef<T>) -> T) -> Arc<T> {
    Arc::new_cyclic(|w| build(SendableSelfRef(w.clone())))
}

// ───────────────────────────────────────────────────────────── Field

/// The kind of a formal access, for exclusivity diagnostics.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Access {
    Read,
    Modification,
}

impl Access {
    fn article(self) -> &'static str {
        match self {
            Access::Read => "a read",
            Access::Modification => "a modification",
        }
    }
}

/// A `var` stored property of a class: a cell with Swift's dynamic exclusivity
/// enforcement, one per property.
///
/// Every accessor takes the property's name, `"Class.property"`, for the trap message.
/// All accessors are `#[track_caller]`, so a trap points at the `.swift` access.
///
/// | Swift | Rust |
/// |---|---|
/// | `obj.p` (a read) | `obj.p.get("C.p")` |
/// | `obj.p = v` | `obj.p.set("C.p", v)` |
/// | `obj.p += v`, `obj.p.append(v)`, `f(&obj.p)` | `{ let __v = v; obj.p.modify("C.p", \|__p\| *__p += __v) }` |
/// | `obj.p.count` (runtime/std projection, no user code) | `obj.p.read("C.p", \|__p\| __p.ts_count())` |
pub struct Field<T> {
    cell: RefCell<T>,
}

impl<T> Field<T> {
    /// A property initialized to `value` (in `alloc`).
    pub const fn new(value: T) -> Self {
        Field { cell: RefCell::new(value) }
    }

    #[cold]
    #[inline(never)]
    #[track_caller]
    fn conflict(&self, at: &'static str, current: Access) -> ! {
        // A failed shared borrow means a modification is in progress. A failed exclusive
        // borrow means a read or a modification is: tell them apart with a shared probe.
        let previous = match current {
            Access::Read => Access::Modification,
            Access::Modification => {
                if self.cell.try_borrow().is_ok() {
                    Access::Read
                } else {
                    Access::Modification
                }
            }
        };
        panic!(
            "Simultaneous accesses to {at}, but modification requires exclusive access. \
             Previous access ({}), current access ({}). Fatal access conflict detected.",
            previous.article(),
            current.article()
        )
    }

    #[track_caller]
    fn shared(&self, at: &'static str) -> Ref<'_, T> {
        match self.cell.try_borrow() {
            Ok(r) => r,
            Err(_) => self.conflict(at, Access::Read),
        }
    }

    #[track_caller]
    fn exclusive(&self, at: &'static str) -> RefMut<'_, T> {
        match self.cell.try_borrow_mut() {
            Ok(r) => r,
            Err(_) => self.conflict(at, Access::Modification),
        }
    }

    /// An instantaneous read: a copy of the value (Swift copies out of a property).
    #[track_caller]
    #[inline]
    pub fn get(&self, at: &'static str) -> T
    where
        T: Clone,
    {
        self.shared(at).clone()
    }

    /// An instantaneous assignment. The old value is dropped *after* the access ends,
    /// so a `deinit` it triggers may access this property again.
    #[track_caller]
    #[inline]
    pub fn set(&self, at: &'static str, value: T) {
        drop(self.replace(at, value));
    }

    /// Assigns and returns the old value.
    #[track_caller]
    #[inline]
    pub fn replace(&self, at: &'static str, value: T) -> T {
        let mut slot = self.exclusive(at);
        std::mem::replace(&mut *slot, value)
    }

    /// Takes the value, leaving `Default::default()` (`nil` for an optional property).
    #[track_caller]
    #[inline]
    pub fn take(&self, at: &'static str) -> T
    where
        T: Default,
    {
        self.replace(at, T::default())
    }

    /// A read access that lasts for `f`: a projection without a copy
    /// (`obj.items.count` → `obj.items.read("C.items", |__p| __p.ts_count())`).
    /// Use it only when `f` runs no user code; otherwise copy with [`Field::get`].
    #[track_caller]
    #[inline]
    pub fn read<R>(&self, at: &'static str, f: impl FnOnce(&T) -> R) -> R {
        f(&self.shared(at))
    }

    /// A modify access that lasts for `f`: compound assignment, a `mutating` method on the
    /// property's value, or passing the property `inout`. Arguments must be evaluated
    /// before the access begins (bind them to locals first), as in Swift.
    #[track_caller]
    #[inline]
    pub fn modify<R>(&self, at: &'static str, f: impl FnOnce(&mut T) -> R) -> R {
        f(&mut self.exclusive(at))
    }

    /// Unchecked access when the object is uniquely borrowed (`deinit` bodies may use it).
    pub fn get_mut(&mut self) -> &mut T {
        self.cell.get_mut()
    }

    /// Consumes the property.
    pub fn into_inner(self) -> T {
        self.cell.into_inner()
    }
}

impl<T: ?Sized, P: RefPtr<Target = T>> Field<WeakRef<T, P>> {
    /// Reads a `weak var`: the object, or `nil` once it is gone.
    #[track_caller]
    #[inline]
    pub fn load(&self, at: &'static str) -> Option<P> {
        self.shared(at).get()
    }
}

impl<T: Default> Default for Field<T> {
    fn default() -> Self {
        Field::new(T::default())
    }
}

impl<T: fmt::Debug> fmt::Debug for Field<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cell.try_borrow() {
            Ok(v) => v.fmt(f),
            Err(_) => f.write_str("<being modified>"),
        }
    }
}

/// For `@derive(PartialEq)` on a class's storage (e.g. a user `==` written as a derive).
impl<T: PartialEq> PartialEq for Field<T> {
    #[track_caller]
    fn eq(&self, other: &Self) -> bool {
        *self.shared("<property>") == *other.shared("<property>")
    }
}
impl<T: Eq> Eq for Field<T> {}
impl<T: PartialOrd> PartialOrd for Field<T> {
    #[track_caller]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.shared("<property>").partial_cmp(&*other.shared("<property>"))
    }
}
impl<T: Hash> Hash for Field<T> {
    #[track_caller]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.shared("<property>").hash(state)
    }
}

// ───────────────────────────────────────────────────────────── self, weak, unowned

/// The object's pointer to itself, stored as the first field of every class
/// (`__rustyswift_self`). It is weak, so it never keeps the object alive.
pub struct SelfRef<T: ?Sized>(Weak<T>);

impl<T: ?Sized> SelfRef<T> {
    /// A self pointer for an object reached through a reference: `self` in a member of a class
    /// with subclasses, whose dispatch trait has no `__rustyswift_self` field to hand out.
    #[inline]
    pub fn of(strong: &Rc<T>) -> SelfRef<T> {
        SelfRef(Rc::downgrade(strong))
    }
}

impl<T: ?Sized + ClassObject> SelfRef<T> {
    /// `self` used as a value inside a method or `init` phase 2: a new strong reference.
    ///
    /// Traps inside `deinit`, where Swift would crash too: the object is being destroyed
    /// and `self` must not escape.
    #[track_caller]
    #[inline]
    pub fn get(&self) -> Rc<T> {
        match self.0.upgrade() {
            Some(rc) => rc,
            None => panic!(
                "Fatal error: `self` escaped from `deinit` (object {:p} is being deallocated)",
                self.0.as_ptr() as *const ()
            ),
        }
    }

    /// `[weak self]`: a weak reference to this object.
    #[inline]
    pub fn weak(&self) -> WeakRef<T> {
        WeakRef(Some(RcWeak::Local(self.0.clone())))
    }

    /// `[unowned self]`: an unowned reference to this object.
    #[inline]
    pub fn unowned(&self) -> Unowned<T> {
        Unowned(RcWeak::Local(self.0.clone()))
    }

    /// `ObjectIdentifier(self)` without a retain.
    #[inline]
    pub fn id(&self) -> ObjectIdentifier {
        ObjectIdentifier(self.0.as_ptr() as *const () as usize)
    }
}

impl<T: ?Sized> fmt::Debug for SelfRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("self")
    }
}
/// The self pointer of a `Sendable` class object (an `Arc`, [`alloc_sendable`]): a
/// [`SelfRef`] that can cross threads.
pub struct SendableSelfRef<T: ?Sized>(std::sync::Weak<T>);

impl<T: ?Sized> SendableSelfRef<T> {
    /// `self` used as a value inside a method or `init` phase 2: a new strong reference. Traps
    /// inside `deinit`, as [`SelfRef::get`] does.
    #[track_caller]
    #[inline]
    pub fn get(&self) -> Arc<T> {
        match self.0.upgrade() {
            Some(arc) => arc,
            None => panic!(
                "Fatal error: `self` escaped from `deinit` (object {:p} is being deallocated)",
                self.0.as_ptr() as *const ()
            ),
        }
    }

    /// `ObjectIdentifier(self)` without a retain.
    #[inline]
    pub fn id(&self) -> ObjectIdentifier {
        ObjectIdentifier(self.0.as_ptr() as *const () as usize)
    }

    /// `[weak self]`: a weak reference to this object.
    #[inline]
    pub fn weak(&self) -> WeakRef<T, Arc<T>> {
        WeakRef(Some(self.0.clone()))
    }

    /// `[unowned self]`: an unowned reference to this object.
    #[inline]
    pub fn unowned(&self) -> Unowned<T, Arc<T>> {
        Unowned(self.0.clone())
    }
}

impl<T: ?Sized> fmt::Debug for SendableSelfRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("self")
    }
}
impl<T: ?Sized> PartialEq for SendableSelfRef<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl<T: ?Sized> Eq for SendableSelfRef<T> {}
impl<T: ?Sized> Hash for SendableSelfRef<T> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// The self pointer does not take part in derived comparisons.
impl<T: ?Sized> PartialEq for SelfRef<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl<T: ?Sized> Eq for SelfRef<T> {}
impl<T: ?Sized> Hash for SelfRef<T> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// A strong reference a `weak` or `unowned` reference can point through: an `Rc` (a class
/// object, a class existential) or an `Arc` (a `Sendable` class object, an actor with
/// `--threads`). [`WeakRef`] and [`Unowned`] take it as their second parameter, `Rc` by default.
pub trait RefPtr: Clone {
    /// The class (or `dyn` protocol) the reference points to.
    type Target: ?Sized;
    /// The matching weak pointer (`rc::Weak` / `sync::Weak`).
    type WeakPtr: Clone;
    /// A weak pointer to the same object.
    fn ts_weak_ptr(&self) -> Self::WeakPtr;
    /// A strong reference, if the object is alive.
    fn ts_upgrade_ptr(weak: &Self::WeakPtr) -> Option<Self>;
    /// The object's address (its identity), alive or not.
    fn ts_weak_addr(weak: &Self::WeakPtr) -> *const ();
}
/// The weak pointer of an `Rc` reference ([`RefPtr`]): an `rc::Weak`, or for a [`SharedObject`]
/// (a `Sendable` object as `AnyObject` or `any P`), a weak reference to the `Sendable` object,
/// with the `dyn` metadata to make a new wrapper of the same type.
pub enum RcWeak<T: ?Sized> {
    Local(Weak<T>),
    Shared(Rc<dyn SharedRevive>, <T as std::ptr::Pointee>::Metadata),
}
impl<T: ?Sized> Clone for RcWeak<T> {
    fn clone(&self) -> Self {
        match self {
            RcWeak::Local(w) => RcWeak::Local(w.clone()),
            RcWeak::Shared(r, m) => RcWeak::Shared(Rc::clone(r), *m),
        }
    }
}
impl<T: ?Sized + ClassObject> RefPtr for Rc<T> {
    type Target = T;
    type WeakPtr = RcWeak<T>;
    #[inline]
    fn ts_weak_ptr(&self) -> RcWeak<T> {
        match (**self).ts_shared_weak() {
            Some(r) => RcWeak::Shared(r, std::ptr::metadata(Rc::as_ptr(self))),
            None => RcWeak::Local(Rc::downgrade(self)),
        }
    }
    #[inline]
    fn ts_upgrade_ptr(weak: &RcWeak<T>) -> Option<Self> {
        match weak {
            RcWeak::Local(w) => w.upgrade(),
            // SAFETY: `raw` is `Rc::into_raw` of a new `Rc<SharedObject<C>>`, and `m` is the
            // metadata of the `Rc<T>` it was made from, a `SharedObject<C>` of the same `C`.
            RcWeak::Shared(r, m) => r.ts_revive().map(|raw| unsafe { Rc::from_raw(std::ptr::from_raw_parts::<T>(raw, *m)) }),
        }
    }
    #[inline]
    fn ts_weak_addr(weak: &RcWeak<T>) -> *const () {
        match weak {
            RcWeak::Local(w) => w.as_ptr() as *const (),
            RcWeak::Shared(r, _) => r.ts_revive_addr(),
        }
    }
}
impl<T: ?Sized> RefPtr for Arc<T> {
    type Target = T;
    type WeakPtr = std::sync::Weak<T>;
    #[inline]
    fn ts_weak_ptr(&self) -> std::sync::Weak<T> {
        Arc::downgrade(self)
    }
    #[inline]
    fn ts_upgrade_ptr(weak: &std::sync::Weak<T>) -> Option<Self> {
        weak.upgrade()
    }
    #[inline]
    fn ts_weak_addr(weak: &std::sync::Weak<T>) -> *const () {
        weak.as_ptr() as *const ()
    }
}

/// A `weak` reference: Swift `weak var x: C?`. Reading it gives `nil` once the object
/// is gone. `WeakRef<dyn P>` holds any object of a class-constrained protocol `P`;
/// `WeakRef<C, Arc<C>>` points to a `Sendable` class object (it is `Send + Sync` when `C` is).
///
/// Construction from a strong reference is by value, so an `Rc<C>` coerces to
/// `Rc<dyn P>` at the call site: `WeakRef::new(obj)` where a `WeakRef<dyn P>` is expected.
pub struct WeakRef<T: ?Sized, P: RefPtr<Target = T> = Rc<T>>(Option<P::WeakPtr>);

impl<T: ?Sized, P: RefPtr<Target = T>> WeakRef<T, P> {
    /// `weak var x: C? = obj`.
    #[inline]
    pub fn new(strong: P) -> Self {
        WeakRef(Some(strong.ts_weak_ptr()))
    }

    /// `weak var x: C? = nil`.
    #[inline]
    pub const fn nil() -> Self {
        WeakRef(None)
    }

    /// `weak var x: C? = optionalObj`.
    #[inline]
    pub fn from_optional(strong: Option<P>) -> Self {
        WeakRef(strong.map(|s| s.ts_weak_ptr()))
    }

    /// Reads the reference: `Some` while the object is alive.
    #[inline]
    pub fn get(&self) -> Option<P> {
        self.0.as_ref().and_then(P::ts_upgrade_ptr)
    }
}

impl<T: ?Sized, P: RefPtr<Target = T>> Clone for WeakRef<T, P> {
    fn clone(&self) -> Self {
        WeakRef(self.0.clone())
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> Default for WeakRef<T, P> {
    fn default() -> Self {
        WeakRef(None)
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> From<P> for WeakRef<T, P> {
    fn from(strong: P) -> Self {
        WeakRef::new(strong)
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> From<&P> for WeakRef<T, P> {
    fn from(strong: &P) -> Self {
        WeakRef(Some(strong.ts_weak_ptr()))
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> From<Option<P>> for WeakRef<T, P> {
    fn from(strong: Option<P>) -> Self {
        WeakRef::from_optional(strong)
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> fmt::Debug for WeakRef<T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.get() {
            Some(_) => f.write_str("(weak)"),
            None => f.write_str("nil"),
        }
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> SwiftDescription for WeakRef<T, P>
where
    Option<P>: SwiftDescription,
{
    fn description(&self) -> String {
        self.get().description()
    }
}

/// Anything that can be stored into a `weak` slot: a class reference, an optional one,
/// or another weak reference. See [`ts_strong`].
pub trait StrongRef {
    /// The strong reference (`Rc<C>`, `Arc<C>`, `Rc<dyn P>`).
    type Ptr: RefPtr;
    /// A new strong reference, or `None` for `nil` (or a dead weak reference).
    fn ts_strong(&self) -> Option<Self::Ptr>;
}
impl<T: ?Sized + ClassObject> StrongRef for Rc<T> {
    type Ptr = Rc<T>;
    fn ts_strong(&self) -> Option<Rc<T>> {
        Some(Rc::clone(self))
    }
}
impl<T: ?Sized> StrongRef for Arc<T> {
    type Ptr = Arc<T>;
    fn ts_strong(&self) -> Option<Arc<T>> {
        Some(Arc::clone(self))
    }
}
impl<T: ?Sized + ClassObject> StrongRef for Option<Rc<T>> {
    type Ptr = Rc<T>;
    fn ts_strong(&self) -> Option<Rc<T>> {
        self.clone()
    }
}
impl<T: ?Sized> StrongRef for Option<Arc<T>> {
    type Ptr = Arc<T>;
    fn ts_strong(&self) -> Option<Arc<T>> {
        self.clone()
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> StrongRef for WeakRef<T, P> {
    type Ptr = P;
    fn ts_strong(&self) -> Option<P> {
        self.get()
    }
}

/// The value side of a store into a `weak` slot, without moving the source (a weak store
/// never needs ownership):
///
/// ```text
/// weak var parent: Node?               obj.parent = p
///   → obj.parent.set("Node.parent", ::rustyswift_rt::WeakRef::from_optional(::rustyswift_rt::ts_strong(&p)))
/// weak var delegate: (any P)?          obj.delegate = d
///   → obj.delegate.set("C.delegate", ::rustyswift_rt::WeakRef::from_optional(
///         ::rustyswift_rt::ts_strong(&d).map(|__o| -> ::std::rc::Rc<dyn P> { __o })))
/// ```
pub fn ts_strong<R: StrongRef + ?Sized>(r: &R) -> Option<R::Ptr> {
    r.ts_strong()
}

/// An `unowned` reference: Swift `unowned let owner: C`. It does not keep the object
/// alive, and reading it after the object is gone traps, as in Swift. `Unowned<C, Arc<C>>`
/// points to a `Sendable` class object.
pub struct Unowned<T: ?Sized, P: RefPtr<Target = T> = Rc<T>>(P::WeakPtr);

impl<T: ?Sized, P: RefPtr<Target = T>> Unowned<T, P> {
    /// `unowned let x: C = obj` (takes the strong reference by value, like [`WeakRef::new`]).
    #[inline]
    pub fn new(strong: P) -> Self {
        Unowned(strong.ts_weak_ptr())
    }

    /// Reads the reference: the object, or a trap if it was deallocated.
    #[track_caller]
    #[inline]
    pub fn get(&self) -> P {
        match P::ts_upgrade_ptr(&self.0) {
            Some(p) => p,
            None => panic!(
                "Fatal error: Attempted to read an unowned reference but object {:p} was already deallocated",
                P::ts_weak_addr(&self.0)
            ),
        }
    }
}

impl<T: ?Sized, P: RefPtr<Target = T>> Clone for Unowned<T, P> {
    fn clone(&self) -> Self {
        Unowned(self.0.clone())
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> From<P> for Unowned<T, P> {
    fn from(strong: P) -> Self {
        Unowned::new(strong)
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> From<&P> for Unowned<T, P> {
    fn from(strong: &P) -> Self {
        Unowned(strong.ts_weak_ptr())
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> fmt::Debug for Unowned<T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(unowned)")
    }
}
impl<T: ?Sized, P: RefPtr<Target = T> + SwiftDescription> SwiftDescription for Unowned<T, P> {
    #[track_caller]
    fn description(&self) -> String {
        self.get().description()
    }
}

// ───────────────────────────────────────────────────────────── identity

/// Swift `ObjectIdentifier`: the identity of a class object (its address). It does not
/// keep the object alive. `Hashable` and `Comparable`, so it works as a dictionary key.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ObjectIdentifier(usize);

impl ObjectIdentifier {
    /// `ObjectIdentifier(x)` → `::rustyswift_rt::ObjectIdentifier::new(&x)`.
    #[track_caller]
    pub fn new<R: ObjectRef + ?Sized>(object: &R) -> ObjectIdentifier {
        object.ts_object_id().expect("Fatal error: ObjectIdentifier of nil")
    }
}

impl SwiftDescription for ObjectIdentifier {
    fn description(&self) -> String {
        format!("ObjectIdentifier(0x{:016x})", self.0)
    }
}

/// Anything `===` accepts: a class reference, an optional one (`nil` has no identity),
/// a [`SelfRef`], or a reference to any of those.
pub trait ObjectRef {
    /// The object's identity, or `None` for `nil`.
    fn ts_object_id(&self) -> Option<ObjectIdentifier>;
}

fn addr<T: ?Sized>(p: *const T) -> ObjectIdentifier {
    ObjectIdentifier(p as *const () as usize)
}

/// The identity of an object reached by reference: a `borrowing` parameter of a class with
/// subclasses is `&dyn C__Class`, whose generated `ObjectRef` impl calls this.
pub fn ts_object_addr<T: ?Sized>(object: &T) -> Option<ObjectIdentifier> {
    Some(addr(object as *const T))
}

impl<T: ?Sized + ClassObject> ObjectRef for Rc<T> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        Some(addr((**self).ts_addr()))
    }
}
impl<T: ?Sized> ObjectRef for Arc<T> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        Some(addr(Arc::as_ptr(self)))
    }
}
impl<T: ?Sized> ObjectRef for SelfRef<T> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        Some(addr(self.0.as_ptr()))
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> ObjectRef for WeakRef<T, P> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        self.get().map(|p| ObjectIdentifier(P::ts_weak_addr(&p.ts_weak_ptr()) as usize))
    }
}
impl<T: ?Sized, P: RefPtr<Target = T>> ObjectRef for Unowned<T, P> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        Some(ObjectIdentifier(P::ts_weak_addr(&self.0) as usize))
    }
}
impl<R: ObjectRef> ObjectRef for Option<R> {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        self.as_ref().and_then(R::ts_object_id)
    }
}
impl<R: ObjectRef + ?Sized> ObjectRef for &R {
    fn ts_object_id(&self) -> Option<ObjectIdentifier> {
        (**self).ts_object_id()
    }
}

/// Swift `a === b` → `::rustyswift_rt::ts_identical(&a, &b)`; `a !== b` → `!ts_identical(&a, &b)`.
/// Two `nil`s are identical, as in Swift.
pub fn ts_identical<A: ObjectRef + ?Sized, B: ObjectRef + ?Sized>(a: &A, b: &B) -> bool {
    a.ts_object_id() == b.ts_object_id()
}

/// Swift's `AnyObject` as a generic constraint (`T: AnyObject` → `T: ::rustyswift_rt::AnyObject`):
/// a strong class reference. It also names the matching weak reference, so generic code can
/// hold `weak var x: T?` (`Field<<T as ::rustyswift_rt::AnyObject>::Weak>`).
pub trait AnyObject: ObjectRef + Clone + 'static {
    /// The weak counterpart of this reference (`nil` by default).
    type Weak: Clone + Default;
    /// `ObjectIdentifier(x)`.
    fn ts_id(&self) -> ObjectIdentifier {
        self.ts_object_id().expect("a class reference is never nil")
    }
    /// A store into a generic `weak` slot.
    fn ts_downgrade(&self) -> Self::Weak;
    /// A read of a generic `weak` slot.
    fn ts_upgrade(weak: &Self::Weak) -> Option<Self>;
}
impl<T: ?Sized + ClassObject> AnyObject for Rc<T> {
    type Weak = WeakRef<T>;
    fn ts_downgrade(&self) -> WeakRef<T> {
        WeakRef::from(self)
    }
    fn ts_upgrade(weak: &WeakRef<T>) -> Option<Self> {
        weak.get()
    }
}
impl<T: ?Sized + ClassObject + Send + Sync> AnyObject for Arc<T> {
    type Weak = Option<std::sync::Weak<T>>;
    fn ts_downgrade(&self) -> Self::Weak {
        Some(Arc::downgrade(self))
    }
    fn ts_upgrade(weak: &Self::Weak) -> Option<Self> {
        weak.as_ref().and_then(std::sync::Weak::upgrade)
    }
}

/// `x as? C` / `x is C` on an `AnyObject` or a class-constrained existential
/// (`Rc<dyn ClassObject>`, `Rc<dyn P>`): `::rustyswift_rt::ts_downcast::<C, _>(&x)`.
pub fn ts_downcast<T: Class, U: ?Sized + ClassObject>(object: &Rc<U>) -> Option<Rc<T>> {
    Rc::clone(object).ts_as_any().downcast::<T>().ok()
}

/// `x as? Animal` for a class with subclasses: `T` is its dispatch trait object
/// (`dyn Animal__Class`), and the object is one when its class or a superclass is `Animal`
/// ([`Class::ts_cast`]).
pub fn ts_downcast_dyn<T: ?Sized + 'static, U: ?Sized + ClassObject>(object: &Rc<U>) -> Option<Rc<T>> {
    let b = ClassObject::ts_cast(Rc::clone(object), std::any::TypeId::of::<T>())?;
    b.downcast::<Rc<T>>().ok().map(|b| *b)
}

/// `x as? C` where `x` is an `any P` of a protocol that is not class-constrained: `object` is
/// the class object `x` holds, if it holds one (`P::__ts_object`, generated).
pub fn ts_downcast_object<T: Class>(object: Option<Rc<dyn ClassObject>>) -> Option<Rc<T>> {
    object.and_then(|o| ts_downcast::<T, dyn ClassObject>(&o))
}

/// [`ts_downcast_object`] to a `Sendable` class (an `Arc<T>`): `object` is the boxed `Arc`
/// `x` holds, if it holds one (`P::__ts_send_object`, generated).
pub fn ts_downcast_send_object<T: 'static>(object: Option<Box<dyn Any>>) -> Option<Arc<T>> {
    object.and_then(|o| o.downcast::<Arc<T>>().ok()).map(|b| *b)
}

/// [`ts_downcast_object`] to a class with subclasses: `T` is its dispatch trait object.
pub fn ts_downcast_dyn_object<T: ?Sized + 'static>(object: Option<Rc<dyn ClassObject>>) -> Option<Rc<T>> {
    object.and_then(|o| ts_downcast_dyn::<T, dyn ClassObject>(&o))
}

/// A class object thrown as an error (`throw Failure()`, `class Failure: Error`): the `any Error`
/// holds a reference to it. `Rc<C>` cannot implement `std::error::Error` (both are foreign to
/// the program), so the program wraps the object in this one type, and a `catch let e as C` or
/// `error as? C` takes the object out and downcasts it ([`ts_error_object`]).
#[derive(Clone)]
pub struct ClassError(pub Rc<dyn ClassObject>);

impl std::fmt::Debug for ClassError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.ts_object_description())
    }
}

impl std::fmt::Display for ClassError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.ts_object_description())
    }
}

impl std::error::Error for ClassError {}

/// The class object an `any Error` holds, if it holds one (a thrown [`ClassError`]); downcast it
/// with [`ts_downcast_object`] or [`ts_downcast_dyn_object`].
pub fn ts_error_object(e: &(dyn std::error::Error + 'static)) -> Option<Rc<dyn ClassObject>> {
    crate::errors::ts_err_ref(e).downcast_ref::<ClassError>().map(|c| Rc::clone(&c.0))
}

// ───────────────────────────────────────────────────────────── printing

impl<T: ?Sized + ClassObject> SwiftDescription for Rc<T> {
    fn description(&self) -> String {
        (**self).ts_object_description()
    }
    #[inline]
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        class_type_name::<Rc<T>>(n)
    }
}
impl<T: ?Sized + ClassObject> SwiftDescription for Arc<T> {
    fn description(&self) -> String {
        (**self).ts_object_description()
    }
    #[inline]
    fn ts_type_name(n: &mut crate::describe::TypeName) {
        class_type_name::<Arc<T>>(n)
    }
}

/// The name of a class reference's class (`T.self` of a generic `T` bound to a class prints
/// `Shield`): [`swift_type_name`], each name without its module when not qualified.
#[inline]
fn class_type_name<R: ?Sized>(n: &mut crate::describe::TypeName) {
    // (a class with subclasses: `Rc<dyn module::Base__Class>`, its dispatch trait object)
    let rust = std::any::type_name::<R>();
    let full = match rust.split_once("dyn ") {
        Some((_, t)) => {
            let path = t.trim_end_matches('>');
            let mut segs: Vec<&str> = path.split("::").collect();
            let last = segs.pop().unwrap_or(path);
            let class = last.strip_suffix("__Class").unwrap_or(last);
            match segs.first() {
                Some(m) => format!("{m}.{class}"),
                None => class.to_string(),
            }
        }
        None => swift_type_name::<R>(),
    };
    if n.is_qualified() {
        n.raw(&full);
        return;
    }
    let mut out = String::new();
    let mut word = String::new();
    for c in full.chars().chain(std::iter::once('\0')) {
        if c.is_alphanumeric() || c == '_' || c == '.' {
            word.push(c);
        } else {
            out.push_str(word.rsplit('.').next().unwrap_or(&word));
            word.clear();
            if c != '\0' {
                out.push(c);
            }
        }
    }
    n.raw(&out);
}

/// The Swift spelling of a type, for the default description of a generic class
/// (`main.Box<Swift.Int>`): `swift_type_name::<Vec<i64>>()` is `"Swift.Array<Swift.Int>"`.
/// A crate type `module::T` is `module.T`, and a class reference `Rc<module::C>` is `module.C`.
pub fn swift_type_name<T: ?Sized>() -> String {
    let rust = std::any::type_name::<T>();
    let mut p = TypeNameParser { s: rust.as_bytes(), i: 0 };
    let out = p.ty();
    if p.i == rust.len() { out } else { rust.to_string() }
}

struct TypeNameParser<'a> {
    s: &'a [u8],
    i: usize,
}

impl TypeNameParser<'_> {
    fn eat(&mut self, c: u8) -> bool {
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn skip_ws(&mut self) {
        while self.s.get(self.i) == Some(&b' ') {
            self.i += 1;
        }
    }

    fn args(&mut self) -> Vec<String> {
        let mut args = vec![];
        if self.eat(b'<') {
            loop {
                self.skip_ws();
                args.push(self.ty());
                self.skip_ws();
                if !self.eat(b',') {
                    break;
                }
            }
            self.eat(b'>');
        }
        args
    }

    fn ty(&mut self) -> String {
        if self.eat(b'(') {
            let mut items = vec![];
            loop {
                self.skip_ws();
                if self.eat(b')') {
                    break;
                }
                items.push(self.ty());
                self.skip_ws();
                self.eat(b',');
            }
            return if items.is_empty() { "()".into() } else { format!("({})", items.join(", ")) };
        }
        if self.eat(b'&') {
            self.skip_ws();
            return self.ty();
        }
        let start = self.i;
        while self.i < self.s.len() && !matches!(self.s[self.i], b'<' | b'>' | b',' | b')' | b' ') {
            self.i += 1;
        }
        let path = std::str::from_utf8(&self.s[start..self.i]).unwrap_or("?").to_string();
        let args = self.args();
        let segs: Vec<&str> = path.split("::").collect();
        let last = *segs.last().unwrap_or(&"?");
        let generic = |name: &str, args: &[String]| format!("Swift.{name}<{}>", args.join(", "));
        match (last, args.len()) {
            ("i64", 0) => "Swift.Int".into(),
            ("i32", 0) => "Swift.Int32".into(),
            ("i16", 0) => "Swift.Int16".into(),
            ("i8", 0) => "Swift.Int8".into(),
            ("usize", 0) => "Swift.UInt".into(),
            ("u64", 0) => "Swift.UInt64".into(),
            ("u32", 0) => "Swift.UInt32".into(),
            ("u16", 0) => "Swift.UInt16".into(),
            ("u8", 0) => "Swift.UInt8".into(),
            ("f64", 0) => "Swift.Double".into(),
            ("f32", 0) => "Swift.Float".into(),
            ("bool", 0) => "Swift.Bool".into(),
            ("String", 0) | ("str", 0) => "Swift.String".into(),
            ("char", 0) | ("Character", 0) => "Swift.Character".into(),
            ("Vec", _) => generic("Array", &args),
            ("Option", _) => generic("Optional", &args),
            ("HashMap", _) => generic("Dictionary", &args[..args.len().min(2)]),
            ("HashSet", _) => generic("Set", &args[..args.len().min(1)]),
            ("Rc" | "Arc" | "Box", 1) => args.into_iter().next().unwrap_or_default(),
            _ => {
                let module = if segs.len() > 1 { segs[0] } else { "main" };
                if args.is_empty() {
                    format!("{module}.{last}")
                } else {
                    format!("{module}.{last}<{}>", args.join(", "))
                }
            }
        }
    }
}

/// The sequence of a `for` loop over class references, consumed (#394): each element is handed
/// out as a second reference and the original is kept until the loop ends, as Swift's iterator
/// keeps the collection's buffer. Without it, an object would be released at the end of its
/// iteration, and its `deinit` would run in the middle of the loop.
///
/// The kept elements are released first, in order, then the ones a `break` left (the field
/// order), so that the objects go in the collection's order.
pub struct KeepAlive<I: Iterator> {
    kept: Vec<I::Item>,
    rest: I,
}

impl<I: Iterator> Iterator for KeepAlive<I>
where
    I::Item: Clone,
{
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        let x = self.rest.next()?;
        self.kept.push(x.clone());
        Some(x)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.rest.size_hint()
    }
}

/// `for x in xs` over class references: see [`KeepAlive`].
pub fn ts_keep_alive<S: IntoIterator>(s: S) -> KeepAlive<S::IntoIter> {
    KeepAlive { kept: Vec::new(), rest: s.into_iter() }
}

// ───────────────────────────────────────────── `Self` of class-constrained protocols

/// A class reference (`Rc<C>`, `Rc<dyn C__Class>`, `Rc<dyn P>`, `Arc<C>`) as the `Self` of a
/// class-constrained protocol's requirement (`func same(_ other: Self) -> Bool`, `func me() ->
/// Self`): the protocol's trait is implemented by each class's object, so a value of `Self`
/// crosses between the reference's impl and the object's as an `Rc<dyn ClassObject>`
/// ([`ts_self_object`]), converted back to the reference type each side has.
#[doc(hidden)]
pub trait TsSelfHandle: Sized {
    /// The reference to the object `o` holds, if its class is this reference's.
    fn ts_from_object(o: &Rc<dyn ClassObject>) -> Option<Self>;
    /// The reference to the object `o` holds, as a reference of `self`'s type: an object of
    /// `self`'s own class reuses `self`'s pointer metadata (the vtable of `dyn P`).
    fn ts_like(&self, o: &Rc<dyn ClassObject>) -> Self;
}

impl<T: ?Sized + ClassObject> TsSelfHandle for Rc<T> {
    #[inline]
    default fn ts_from_object(o: &Rc<dyn ClassObject>) -> Option<Self> {
        ts_downcast_dyn::<T, dyn ClassObject>(o)
    }
    #[inline]
    fn ts_like(&self, o: &Rc<dyn ClassObject>) -> Self {
        if (**o).ts_object_type_id() == (**self).ts_object_type_id() {
            let meta = std::ptr::metadata(Rc::as_ptr(self));
            let p: *const T = std::ptr::from_raw_parts((**o).ts_addr(), meta);
            // SAFETY: `p` is the object `o` holds, in an `Rc` allocation (an object is only ever
            // one), of the dynamic type of `self`'s, so `self`'s metadata describes it; the
            // count taken is the one the new `Rc` gives back.
            unsafe {
                Rc::increment_strong_count(p);
                return Rc::from_raw(p);
            }
        }
        Self::ts_from_object(o).expect("rustyswift: a 'Self' of another class")
    }
}

impl<T: Class> TsSelfHandle for Rc<T> {
    #[inline]
    fn ts_from_object(o: &Rc<dyn ClassObject>) -> Option<Self> {
        ts_downcast::<T, dyn ClassObject>(o)
    }
}

impl<T: ?Sized + ClassObject> TsSelfHandle for Arc<T> {
    #[inline]
    default fn ts_from_object(o: &Rc<dyn ClassObject>) -> Option<Self> {
        Rc::clone(o).ts_as_any().downcast::<Arc<T>>().ok().map(|a| Arc::clone(&a))
    }
    #[inline]
    fn ts_like(&self, o: &Rc<dyn ClassObject>) -> Self {
        if (**o).ts_object_type_id() == (**self).ts_object_type_id() {
            let meta = std::ptr::metadata(Arc::as_ptr(self));
            let p: *const T = std::ptr::from_raw_parts((**o).ts_addr(), meta);
            // SAFETY: as for `Rc`: a `Sendable` object is only ever in an `Arc`.
            unsafe {
                Arc::increment_strong_count(p);
                return Arc::from_raw(p);
            }
        }
        Self::ts_from_object(o).expect("rustyswift: a 'Self' of another class")
    }
}

impl<T: Class> TsSelfHandle for Arc<T> {
    #[inline]
    fn ts_from_object(o: &Rc<dyn ClassObject>) -> Option<Self> {
        if (**o).ts_object_type_id() != std::any::TypeId::of::<T>() {
            return None;
        }
        let p = (**o).ts_addr() as *const T;
        // SAFETY: the object is a `T` (checked above), in an `Arc` allocation.
        unsafe {
            Arc::increment_strong_count(p);
            Some(Arc::from_raw(p))
        }
    }
}

/// A class reference as the `Rc<dyn ClassObject>` a requirement's `Self` crosses as
/// ([`TsSelfHandle`]).
#[doc(hidden)]
#[inline]
pub fn ts_self_object<H: ClassObject>(h: H) -> Rc<dyn ClassObject> {
    Rc::new(h)
}

// ───────────────────────────────────────────── casts to a generic type or `Self`

/// `x as? T` (`x is T`, `x as! T`) where `T` is a generic parameter, or `Self` in a protocol
/// extension: a value of `T` itself, or, when `T` is a class reference, the reference to the
/// object `x` holds if its dynamic class is `T`'s class or a subclass (`Leaf()` in an `Any` is a
/// `Node`). `value` is what `x` holds, `object` its class object, if it holds one.
#[doc(hidden)]
pub trait TsAnyCast: Sized {
    fn ts_any_cast(value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<Self>;
}

impl<T: Clone + 'static> TsAnyCast for T {
    #[inline]
    default fn ts_any_cast(value: &dyn Any, _object: Option<Rc<dyn ClassObject>>) -> Option<Self> {
        value.downcast_ref::<T>().cloned()
    }
}

impl<T: ?Sized + ClassObject> TsAnyCast for Rc<T> {
    #[inline]
    fn ts_any_cast(value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<Self> {
        if let Some(r) = value.downcast_ref::<Rc<T>>() {
            return Some(Rc::clone(r));
        }
        object.and_then(|o| <Rc<T> as TsSelfHandle>::ts_from_object(&o))
    }
}

/// `x as? Self` in an extension of a class-constrained protocol, with `self` at hand: the
/// trait's `Self` may be the existential itself (`any P`, `Rc<dyn P>`, which every value of
/// `any P` is), so for a reference the class of `self`'s object decides: the object `x` holds,
/// if it is of that class ([`TsSelfHandle::ts_like`]) or downcasts to `Self`'s.
#[doc(hidden)]
pub trait TsSelfCast: TsAnyCast {
    fn ts_self_cast(&self, value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<Self>;
}

impl<T: TsAnyCast> TsSelfCast for T {
    #[inline]
    default fn ts_self_cast(&self, value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<Self> {
        T::ts_any_cast(value, object)
    }
}

impl<T: ?Sized + ClassObject> TsSelfCast for Rc<T> {
    #[inline]
    fn ts_self_cast(&self, _value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<Self> {
        let o = object?;
        if (*o).ts_object_type_id() == (**self).ts_object_type_id() {
            return Some(self.ts_like(&o));
        }
        <Rc<T> as TsSelfHandle>::ts_from_object(&o)
    }
}

/// See [`TsAnyCast`].
#[doc(hidden)]
#[inline]
pub fn ts_any_cast<T: TsAnyCast>(value: &dyn Any, object: Option<Rc<dyn ClassObject>>) -> Option<T> {
    T::ts_any_cast(value, object)
}

/// The class object a value of a generic type is, when it is a class reference (for
/// [`ts_any_cast`]).
#[doc(hidden)]
pub trait TsObjectOf {
    fn ts_object_of(&self) -> Option<Rc<dyn ClassObject>>;
}

impl<T: ?Sized> TsObjectOf for T {
    #[inline]
    default fn ts_object_of(&self) -> Option<Rc<dyn ClassObject>> {
        None
    }
}

impl<T: ?Sized + ClassObject> TsObjectOf for Rc<T> {
    #[inline]
    fn ts_object_of(&self) -> Option<Rc<dyn ClassObject>> {
        Some(ts_self_object(Rc::clone(self)))
    }
}

/// See [`TsObjectOf`].
#[doc(hidden)]
#[inline]
pub fn ts_object_of<T: ?Sized>(value: &T) -> Option<Rc<dyn ClassObject>> {
    value.ts_object_of()
}

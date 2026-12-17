# Downcasts from `any P` to a class (#392)

`d as? Sub`, where `d: any Describable` and `Describable` is not class-constrained, did not
compile. `any Describable` is a `Box<dyn Describable>`, but the casts take an `Rc` of a class
object (`ts_downcast`, `ts_downcast_dyn`). This was so for every class, not only classes with
subclasses. Casts from `AnyObject`, from class-constrained protocols and from superclasses
already worked.

**Decision.** The protocol gets a hidden method that returns the class object an `any P` holds:
```rust
fn __ts_object(&self) -> Option<Rc<dyn ClassObject>> { None }   // in `trait P`
fn __ts_object(&self) -> Option<Rc<dyn ClassObject>> {           // in the impls for class references
    Some(Rc::clone(self) as Rc<dyn ClassObject>)
}
```
- The impls for class references are `impl<__T: P + Class> P for Rc<__T>` and
  `impl P for Rc<dyn C__Class>`. A value type keeps the default `None`.
- The cast lowers to `ts_downcast_object::<C>(d.__ts_object())`. For a class with subclasses it is
  `ts_downcast_dyn_object::<dyn C__Class>(…)`, with the type arguments the cast names
  (`d as? Wrapped<Double>` → `dyn Wrapped__Class<f64>`), as for a cast from a class reference.
  `is` and `as!` add the same suffixes as the other class casts.
- The method is only added to protocols that such a cast uses. `object_cast_impls` patches the
  lowered trait and impls after every body is lowered, the top-level code included.
  Programs without the cast keep their lowering.
- The generic forwarder loses its `?Sized` bound. The unsizing to `Rc<dyn ClassObject>` needs a
  sized `__T`. A `Class` is always sized (it has an associated constant), so the impl covers the
  same types.

**Still not supported:**
- casts from an `any P` to a struct or an enum. RustySwift has no runtime type information for
  values, and the error says so;
- casts from a library's protocol.

Test: `tests/run/existential_class_downcast`.

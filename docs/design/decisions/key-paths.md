# Key paths as values

**Decision.** A key path literal (`\Person.name`, `\.address?.city`, `\[Int].[0]`) is a value of
the runtime type `::rustyswift_rt::KeyPath<Root, Value>` (`crates/rustyswift-rt/src/key_path.rs`)
wherever a function is not expected. Where a function is expected it is still the closure the
parser makes of it (SE-0249), lowered exactly as before: `xs.map(\.name)` is
`xs.ts_map_ref(|__dollar0| (*__dollar0).name.clone())`, and every program that does not use a key
path as a value lowers to the same Rust as before (`tests/lowering/same_as_base.sh`: only the
no-ICE corpus file that had `let k = \C.x` changes).

**One runtime type for three Swift classes.** `KeyPath`, `WritableKeyPath` and
`ReferenceWritableKeyPath` all lower to `KeyPath<R, V>`. Swift's `WritableKeyPath` is a subclass of
`KeyPath`, so a writable path is used wherever a read-only one is expected (`[KeyPath<P, Int>]`
holding writable paths, `func f(_ kp: KeyPath<T, V>)` called with one); one Rust type gives that
without conversions. The value holds:

- a getter `Rc<dyn Fn(&R) -> V>`, which returns a copy of the value (for a class, the reference);
- for a writable path, a setter `Rc<dyn Fn(&mut R, V)>`;
- for a reference-writable path, also a setter `Rc<dyn Fn(&R, V)>`, which changes the value
  through a class reference on the way and so needs only the root's value (`let dog = Dog()`,
  `dog[keyPath: \Dog.tricks] = 2`);
- the root's type and the components as text, for `==`, hashing and `description`.

A setter replaces the whole value. Swift's writable key paths project a value in place (a
`_modify` accessor); here a change below the value, `p[keyPath: kp].append(x)`,
`p[keyPath: kp] += 1`, `f(&p[keyPath: kp])`, is a get, a change of the copy and a set, which is
how Swift's semantics read for a path through a computed property with a setter. It is the
mechanism of `writeback.rs` (#366): `is_writeback` counts `x[keyPath: kp]`, whose value is not a
class reference, as a property with a setter.

**Lowering** (`lower/key_path.rs`). The getter and the setter are written as RustySwift closures and
lowered like any other closure, so a component is whatever the member access lowers to (a field, a
class `Field`'s `get`/`modify`, a computed property's getter and `ts_set_…`, an Array or Dictionary
subscript, an optional chain):

```text
\Person.address!.city  →  { let __kpa1 = ();
    KeyPath::ts_writable("Person", String::from(".address!.city"), __kpa1,
        |__key_path_root: &Person, __kp_args: &()| -> String { copy root.address!.city },
        |__key_path_root: &mut Person, __kp_args: &(), __kp_value: String| root.address!.city = __kp_value) }
```

The arguments of the subscripts in the path are evaluated when the key path is made (as in
Swift: `let kp = \Person.history[i]` keeps the `i` of that moment), into a tuple `(a0, a1, ())`
that the runtime keeps and hands to the closures as `__kp_args`, so neither closure captures
anything. Their text (`debugDescription`) is part of the path's identity: `\[Int].[0]` and
`\[Int].[1]` differ.

Which class the path is decides whether there is a setter and whether it needs a mutable root
(`key_path_shape`). Starting from writable, each component keeps or lowers it: a `let` stored
property (`StructInfo::let_fields`, new), a get-only computed property, a property or subscript
of a standard-library type other than an Array element or a Dictionary value, or an unknown one
makes the path read-only; a settable property or subscript of a class makes it reference-writable
(whatever came before: the class reference is only read); an optional chain makes the whole path
read-only and its value optional (`\Person.address?.city` is `KeyPath<Person, String?>`); a force
unwrap keeps it. A path whose value type the type environment does not know gets no setter.

**Where a key path literal is a value.** The parser marks a literal written as a call's argument
(`KeyPathExpr::call_arg`), since a function is expected there in every program that compiled
before. It is a value when the type expected is a key path type (an annotation, a parameter, a
collection element), or when it is not a call's argument and no function is expected; and as an
argument of `print`/`debugPrint`, which take `Any`. A user function's key path parameter
(`func sorted<T, V>(_ xs: [T], by kp: KeyPath<T, V>)`) gets its root from what the other arguments
bind (`generic_bindings`), so `sorted(people, by: \.age)` works.

**Reading and writing.** `x[keyPath: kp]` is `KeyPath::ts_get(&kp, &x)`; a literal there gets
`x`'s type as its root. `x[keyPath: kp] = v` is `ts_set(&kp, &mut x, v)`, or `ts_set_ref(&kp, &x, v)`
for a reference-writable path; `op=` is a get, the operation and a set, with the key path made
once. `kp.appending(path: next)` is `KeyPath::appending(&kp, &next)`; its class follows Swift's
overloads (a reference-writable `next` makes it reference-writable, otherwise any read-only part
makes it read-only).

**Diagnostics** are Swift's, from the static type the type environment knows: "cannot assign
through subscript: 'kp' is a read-only key path" (and "cannot assign to property", "left side of
mutating operator isn't mutable", "cannot use mutating member on immutable value", "cannot pass
immutable value as inout argument", with "key path is read-only" for a literal); "key path of
type 'KeyPath<String, Int>' cannot be applied to a base of type 'Person'"; "cannot convert key
path root type 'Address' to contextual type 'Person'"; "cannot infer key path type from context;
consider explicitly specifying a root type"; "value of type 'Person' has no member 'nope'". The
runtime check behind the static one (`ts_set` on a path without a setter traps) is only reached
when the static type was not known.

**Deviations from Swift.**

- `PartialKeyPath` and `AnyKeyPath` are not supported (an error): they read a value as `Any`.
- `description` is `\Root.components` for every path. Swift prints that for stored properties
  of structs, tuples and `.self`, but `<computed 0x… (Type)>` for class properties, computed
  properties and subscripts; RustySwift prints the component (`\Dog.tricks`, `\[Int].[0]`,
  `\Person.scores["math"]`).
- Two key paths are equal when their root types and components are, as text; Swift compares the
  components' identity (the same property reached through two spellings is one component in
  Swift). `==` and hashing work between key paths of one Rust type (`KeyPath<R, V>` with the same
  `R` and `V`), not across value types as Swift's `AnyKeyPath` equality does.
- A key path literal as the argument of a function whose parameter type is not known to be a key
  path (a generic `T`, a Rust function) is a function, as before.
- `type(of: kp)` does not tell the three classes apart.
- Writing through a key path is a get and a set of the whole value (see above), so a writable path
  into an Array element copies the element.

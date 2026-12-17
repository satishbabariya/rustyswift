# #444: class properties of Rust types

**Problem.** Reading a class's stored property copies it: `Clone::clone(&self.p)` for a `let`,
`self.p.get(label)` for a `var` (a checked cell). A method called on the property ran on that
copy. So a class could not hold a value that is not `Clone` (`mpsc.Receiver`, `JoinHandle`,
`File`, `Mutex`). A Rust method that changes its receiver (`queue.push_back(x)` on a `var`) also
silently changed only the copy.

**Decision.** A method call whose receiver is a stored class property of a *Rust type* runs on
the property in place:

- `let` property: the field is borrowed in place, `self.rx.try_recv()`. A `let` field is not in
  a cell, so a borrow it returns may outlive the call (`obj.items.front()`).
- `var` property: one `modify` access, through the same path as a `mutating` call on the
  property (`class_mutating_call`). The arguments are evaluated first, and the call is
  `obj.p.modify("C.p", |__p| (*__p).push_back(__h))`. The lowering cannot tell `&self` from
  `&mut self` for a Rust method, and a modify access is correct for both.
- Exceptions, which keep the copy:
  - A method named `into…` consumes its receiver.
  - On a `var`, a method in `RUST_BORROWING_METHODS` (`get`, `front`, `iter`, `keys`, `lock`,
    …) returns a shared borrow into the value, which cannot leave the access. A method that
    borrows mutably (`entry`, `iter_mut`, `drain`) is not in that list. It runs inside the
    access, so returning its borrow is a compile error rather than a silent change to a copy.

A "Rust type" is a property type that is a dotted path (`std.sync.mpsc.Receiver<Int>`) or a
single name that is not a Swift core type, a type of the program, a generic parameter or an
imported rustyswift library's type (`Arc<…>`, `VecDeque<Int>` after `import`). Core types
(`[T]`, `String`, `T?`) keep their copy semantics and the runtime's Swift methods.

Also in this change:

- `std.collections.VecDeque<Int>.new()` and `std.collections.BTreeMap<String, Int>()` give a
  stored property its type (`call_type` for `ExprKind::Specialize`, #442).
- `items.append(x)` in a class initializer changes the property's local in place, as
  `self.items.append(x)` already did. Before, it changed a copy.

**Deviation from Swift.** None visible. Swift's property reads are copies, and a copy of a value
type cannot be told apart from an in-place access to it. The method names in
`RUST_BORROWING_METHODS` are a heuristic. A borrow-returning method that is missing from the list
gives a lifetime error that names the access.

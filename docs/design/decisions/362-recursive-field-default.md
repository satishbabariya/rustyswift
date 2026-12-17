# 362: a field default that constructs its own struct is a function

A stored-property default (`var kids: [V] = …`) is inlined at each memberwise construction that
omits the field. If the default constructs its own struct without that field, inlining never
terminates: `struct V { let s = V(a: 1)...V(a: 2) }` doubles the work at every level. rustyswift-fuzz
found this, and rustyswiftc ran out of memory on it. The expression depth guard bounds only the depth.

`default_fns.rs` builds a graph once per crate. Each (struct, field) default points to the
defaults it would inline: for each crate struct it constructs with the memberwise initializer (the
same test as `construct`), the defaulted fields it leaves out. Closure bodies inside the default
count. An `.init(…)` whose type is not written counts as "any". A default that can reach itself in
this graph is lowered once, as `static func __default_<field>() -> T { default }` in the struct's
inherent impl. Each memberwise construction that omits the field calls `V::__default_kids()`.

A closure-typed field is the exception. A function return type is `impl FnMut`, while a stored
closure is `Rc<dyn Fn>`, so the function returns `[T]` and the call site takes
`.pop().unwrap()`.

This is Swift's semantics. The default is evaluated per construction, in field order, and it
recurses only as far as the program's own condition lets it
(`var kids: [Tree] = more() ? [Tree(id: n)] : []`). A default that always recurses overflows the
stack at run time, as it does in Swift. rustc also warns "function cannot return without
recursing", pointing at the property.

Every other default is still inlined. That includes one that constructs its own struct but passes
the field (`[Node(value: 0, children: [])]`). No benchmark, app, conformance or run program
changes its lowering, apart from the new test.

A struct that stores itself by value (`let supported: ClosedRange<Version>`) is still rejected, as
in Swift ("value type 'Version' cannot have a stored property that recursively contains it", see
#371). The original fuzz input is now that error (`tests/fail/recursive_value_field_default.swift`).

`Lcx::inlining_defaults` stays as a backstop. If an inlined default is re-entered because the
graph missed a construction, rustyswiftc reports an error instead of expanding forever.

# 351: element closures that only read their element are lent it

Swift passes each element to `map`, `filter`, `reduce`, `compactMap`, `forEach`, `contains(where:)`,
`allSatisfy`, `first(where:)` and `count(where:)` closures as a copy. The runtime's generic
methods do the same: `ts_elems()` clones every element, and `filter` clones it again for the
predicate.

When the compiler can prove that a closure only reads its element, it calls the runtime method's
borrowing form instead (`rustyswift_rt::element_ref`: `ts_filter_ref`, `ts_map_ref`, …). Its
parameter is lowered as a borrowed name (`(*__dollar0).score`, through `deref_names`). The
method then copies only what it returns: the kept elements of `filter`, and the found element of
`first(where:)`.

**The proof** (`lower/element_ref.rs`) is syntactic and conservative. It applies only when all of
these hold:

- The receiver is an Array whose element type is a non-`Copy` value type: a concrete struct or
  enum, `String`, or a collection. It is not generic, a class, a tuple, a function or an optional.
- The argument is a closure literal with a single-expression body, no written parameter types,
  no capture list, and no `async` or `throws`.
- Every use of the element is one of:
  - a borrow:
    - the base of a member;
    - the receiver of a non-mutating method of a builtin type;
    - an operand of a comparison of builtin types;
    - an interpolated value;
    - the operand of `copy`;
  - a member chain whose value is a `Copy` scalar.

Any other use keeps the owned form:

- the element as an argument, returned whole, in an arithmetic or `+` operand, or in a nested
  closure;
- a function value such as `xs.map(f)`;
- a generic function's `xs.map { f($0) }`.

So does any expression kind the analysis does not look into.

**Escaping fields.** A `map`, `compactMap` or `reduce` body that is a member chain of a
non-`Copy` type (`records.map { $0.name }`) is lowered as `copy $0.name`. The escaping field is
copied once and the element is not copied at all. Before, the whole element was copied and then
the field was moved out.

**No observable change.** The borrowing forms visit the elements in the same order, once each,
so effects on captured state are unchanged. A closure that mutates captured state through a
method call or an assignment is not proven read-only, and keeps the owned form anyway. Copying a
value type has no observable effect. `tests/run/element_closures_lent` prints the same on main.

Sorting benchmark: callgrind instructions 3.89 G → 3.15 G (−19%). Wall time, best of 12 runs:
0.459 s → 0.41 s. graph and wordfreq are unchanged.

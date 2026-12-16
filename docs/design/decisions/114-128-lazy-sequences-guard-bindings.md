# #114 and #128: lazy sequences, `swap`, `repeatElement`; bindings in `where` guards

## #114: decision

The runtime gains the following (`crates/tswift-rt/src/lazy.rs`):

- `swap(&a, &b)`, lowered to `std::mem::swap`.
- `repeatElement(_:count:)`, which returns an Array.
- `sequence(first:next:)`, with or without a trailing closure.
- `Lazy<I>`, a lazy sequence wrapped around a Rust iterator.
  - Its sources are `.lazy` on any clonable `IntoIterator` (Arrays, ranges, `1...`) and `sequence(first:next:)`.
  - The adapters, `map`, `filter`, `compactMap`, `prefix`, `prefix(while:)` and `dropFirst`, build new lazy sequences and run nothing.
  - Reading the sequence runs the closures. The reads are `Array(seq)`, `first(where:)`, `first`, `contains(where:)`, `reduce`, `forEach` and `for … in`.

No lowering changes were needed. The existing name mangling (`sequence__first_next`, `repeatElement___count`) and method renames (`ts_map`, `ts_filter`) reach these items, because a type's inherent methods take precedence over the eager `SwiftSequence` trait methods.

## #114: deviations

- **A lazy sequence is single-pass.** Reading it consumes it, and a second read traps. Its closures are `FnMut` and may capture mutable state (`evaluated.append(n)`), so the iterator cannot be cloned.
- **Printing a lazy sequence directly is not supported.** Wrap it in `Array(…)` first.

## #128: decision

A `where` guard cannot move a pattern binding in Rust. So the guard rebinds each one from a borrow:

```rust
let w = Unref::new(Unref::new(&w).ts_unref()).ts_unref().clone();
```

- The inner part is the value of a `Copy` binding, whether the scrutinee was matched by value or by reference.
- For any other binding the inner part is a `&T`, and `.clone()` turns it into the copy that a Swift binding is.

The arm body keeps the existing rebinding, which moves the binding.

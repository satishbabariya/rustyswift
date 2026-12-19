# Throwing closures for the standard library's `rethrows` algorithms

**Decision.** A call of a standard-library algorithm whose closure throws calls the algorithm's
*throwing twin*. The twin is a second copy of the algorithm, written in RustySwift in
`stdlib/Rethrows.swift`: `ts_rethrows_sorted(by:)`, `ts_rethrows_reduce(_:_:)`, and so on. It is
declared `throws`, and its closure parameter is `throws` too. A call whose closure does not throw
is lowered exactly as before, so the plain algorithms, and every program that does not pass them
a throwing closure, compile to the same code.

Swift declares these algorithms `rethrows`: the call throws if and only if its closure does. In
RustySwift a throwing closure returns a `Result`, so it has a different type from a closure that
does not throw. One generic algorithm cannot take both without making the plain path test a
`Result` for every element. Two copies, picked at compile time, keep the plain path as it was.

**Which algorithms** (`RETHROWS_TWINS`, `lower/expr.rs`): `sorted(by:)`, `sort(by:)`, `min(by:)`,
`max(by:)`, `reduce(_:_:)`, `reduce(into:_:)`, `count(where:)`, `flatMap(_:)`, `prefix(while:)`,
`drop(while:)`, the four forms of `split(…whereSeparator:)`, `last(where:)`, `lastIndex(where:)`,
`elementsEqual(_:by:)`, `starts(with:by:)`, `lexicographicallyPrecedes(_:by:)` and
`partition(by:)`. A String has its own twins of `split(whereSeparator:)`, `prefix(while:)` and
`drop(while:)`, because its pieces are Strings.

The algorithms that already took a throwing closure (`map`, `compactMap`, `filter`, `forEach`,
`allSatisfy`, `contains(where:)`, `first(where:)`, `firstIndex(where:)`) keep their runtime
adapters (`ts_try_*`, `try_closure_shape`). Those wrap the closure so that the plain algorithm
records the first error and stops. `removeAll(where:)` joins them (`ts_try_pred_false`): after
an error no further element is removed. A twin of it would need to shrink the Array, and a core
`extension Array` method only gets the elements, not the Array.

`elementsEqual(_:by:)`, `starts(with:by:)` and `lexicographicallyPrecedes(_:by:)` did not exist
before, even without a throwing closure. Their plain forms are new in `Sequence.swift`, and a
trailing closure gets the label `by`.

**When.** The call is inside `try` (`any_try`), the method is one of the above with matching
labels, the program does not declare a method of that name on the receiver, the receiver is not
an Optional, and the closure argument throws. That is a closure literal with a `throw`, or with a
`try` of its own (not one inside a nested closure or inside a `do` with a catch-all), or a
function or local of a throwing function type (`sorted(by: less)`). `rethrows_twin` renames the
call. The closure is lowered as a throwing closure with no adapter (`RETHROWS_SHAPE`). The call is
a known throwing call, so `try xs.min { … }!` takes the error at the call, not after the `!`.

Such a call without `try` is "call can throw but is not marked with 'try'", with the note "call
is to 'rethrows' method `sorted`, but its closure argument can throw". That is Swift's message.
It covers the adapter algorithms too.

**Order of calls.** Each twin calls its closure in the order Swift's algorithm does, so the first
error is the one Swift throws, and the closure is not called after it. `sorted(by:)` and
`sort(by:)` use Swift's insertion sort up to 20 elements, the same pairs in the same order. Above
20 they use a stable merge sort. The result is the same as the plain `sorted(by:)` (Rust's stable
sort), but the pairs compared differ from Swift's. `last(where:)` and `lastIndex(where:)` search
from the end. `split` stops testing once `maxSplits` pieces are split off. On an error,
`sort(by:)` of up to 20 elements and `partition(by:)` leave the Array partly reordered, as Swift
does. A longer `sort(by:)` leaves it as it was.

**`try?` of an optional.** `try? xs.min { try … }` is an `Int?`, not an `Int??` (SE-0230). The
lowering now adds `.flatten()` when the operand's type is an optional. That also fixes
`try? f()` for a `func f() throws -> Int?`.

**A comparator closure's parameters.** The plain `sorted(by:)`, `sort(by:)`, `min(by:)` and
`max(by:)` give their closure `&T`s. A comparator parameter passed as the argument of a function
parameter of a concrete type (`sorted { key($0) < key($1) }` with `func key(_: Int)`) is now cloned
(`closure_comparator`, `FnCtx::comparator_params`, `arg_for_param`). Before, that was a type
mismatch. Programs that compiled before lower as they did (`tests/lowering/same_as_base.sh`: only
`try?` of an optional, which is now flattened, and the new tests differ).

**Not covered.** A Substring's `split`, `prefix(while:)` and `drop(while:)`, and a String's
`split(maxSplits:…)`/`split(omittingEmptySubsequences:…)`, take only a closure that does not
throw. The twins of a lazy sequence's `map`/`filter` do not exist. A lazy closure runs when the
elements are read, so `try` would go there.

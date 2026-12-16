# #174, #175 — statics through user inits; ranges are copied

## #174 — `static let x = T(rawValue: 1)` with a user-written `init`

**Decision.** Whether a stored static is a Rust associated `const` or lazily initialized is
decided after the whole file is indexed. A call `T(args)` stays `const` only when `T` is a
struct whose memberwise initializer it uses (no user `init` with the call's labels), with
constant arguments; anything else (a user-written init, an enum's `init(rawValue:)`, a class)
is lazy.

## #175 — ranges used after a subscript or a `for`

**Decision.** Swift ranges are values that are copied. Subscripting with a range already
borrows it; `for i in r` with a named `Range`/`ClosedRange` now iterates a clone, so `r` stays
usable.

**Deviations.** Passing a range to a crate function still moves it, like any non-`Copyable`
value in tswift (write `copy r` to keep using it).

# #130, #153: the `Result` API, `OptionSet`

## #130: `Result(catching:)`, `Result<T, E>.success(v)`, `Result<T, Error>`
**Decision.** `Error` written as a type (with no crate type of that name) means `any Error`,
`Box<dyn Error>`, so `Result<Int, Error>` is `Result<i64, Box<dyn Error>>`, as untyped `throws` is.

**Lowering.**
- `Result { try f() }` and `Result(catching: { … })` lower to
  `::tswift_rt::ts_result_catching(|| …)`. The closure is lowered as `() throws -> _`, so its error
  type is `Box<dyn Error>`, and the result is `Result<T, Box<dyn Error>>`.
- `Result<Int, E>.success(v)` and `.failure(e)` (a member call on a specialized `Result` type) lower
  to `Result::<i64, E>::Ok(v)` and `Err(e)`.
- `.success(v)` and `.failure(e)` against an expected `Result<T, E>` lower their payload against
  `T` or `E`. With `E = any Error`, a concrete error is boxed (`.failure(NetError.timeout)`).
- The runtime implements `SwiftDescription` for `dyn Error`, using `Display`, so a
  `Result<T, any Error>` prints.

**Deviations.** A boxed error prints its description, `failure(timeout)`. Swift prints the dynamic
type, `failure(main.NetError.timeout)`.

## #153: `OptionSet`
**Decision.** A struct that conforms to `OptionSet` derives `PartialEq, Eq, Hash, Clone, Copy` and
implements the runtime trait `SwiftOptionSet`. The compiler generates only the raw-value
accessors; the runtime's provided methods implement the set algebra in terms of them: `contains`,
`insert` (returns `(inserted, member)`), `remove`, `update(with:)`, `union`, `intersection`,
`symmetricDifference`, `subtracting`, the `form…` and `subtract` mutators, `isSubset(of:)`,
`isSuperset(of:)`, `isDisjoint(with:)` and `isEmpty`.

**Lowering.**
- `impl SwiftOptionSet for T { type RawValue = <rawValue's type>; fn ts_raw(&self) { self.rawValue }
  fn ts_from_raw(r) { T { rawValue: r } } }`. With a user `init`, `ts_from_raw` calls
  `T::init__rawValue(r)`.
- An array literal whose expected type is an option set is
  `SwiftOptionSet::ts_from_elems([..])`, the union of its elements. `[]` is the empty set.
- An implicit member expression whose expected type is a struct or class, not an enum, names a
  static property (`.read`) or a static method call (`.at(5)`) of that type. This applies to any
  type, not only to option sets.
- The arguments of the set-algebra methods are lowered against the receiver's type, so
  `p.insert(.write)` and `p.formUnion([.execute])` resolve. The type environment types the results
  of `union` and the other algebra methods.

**Deviations.** None in behaviour. A `static let` initialized through a user-written
`init(rawValue:)` is still rejected as a non-const call in a constant (pre-existing; the memberwise
initializer works).

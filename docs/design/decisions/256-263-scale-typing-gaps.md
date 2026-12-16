# Expression typing gaps found by the scale test (#256, #258, #261, #262, #263)

The scale test (tests/apps) found five small gaps. Each was a missing case in type inference
or in the runtime, so none of them changes a design.

- **#256.** In `opt == name`, the non-optional side is promoted as `Some(name.clone())` when it
  is a place, so the comparison only reads it, like every other comparison operand.
- **#258.** A Dictionary's `keys` and `values` have the types `[K]` and `[V]`, which is what
  the runtime's `ts_keys`/`ts_values` return. Closures over them (`d.values.filter { … }`)
  get typed parameters.
- **#261.** The runtime gains `split(separator:maxSplits:omittingEmptySubsequences:)` on
  String (a `Character` separator), next to the other `split` overloads.
- **#262.** `split` and `components(separatedBy:)` on a String have the type `[String]`. With
  that type, `parts.last == "*"` lifts the literal to an optional.
- **#263.** In `c ? 0 : x / 2.0`, when one branch is a numeric literal and there is no
  expected type, the literal takes the other branch's numeric type, as in Swift.

# A Foundation-style string subset (#278)

The runtime gains `tswift_rt::foundation`, which contains:

- `CharacterSet`, with the common class sets, `init(charactersIn:)`, `contains`, `union` and
  `inverted`;
- the `FoundationString` trait (`trimmingCharacters(in:)`, `capitalized`,
  `padding(toLength:withPad:startingAt:)`, `range(of:)`);
- `ts_format` for `String(format:)`.

None of this depends on Foundation. The book page `reference/foundation.md` is the list of what is
supported.

**`CharacterSet`** is a runtime struct exported by the prelude, so `CharacterSet.letters` and
`CharacterSet(charactersIn:)` lower like the members of any type: `CharacterSet::letters` is an
associated `const`. A set is a bit mask of classes, a list of scalars, nested sets for `union`, and
an inversion flag. The compiler only has to:

- lower `.whitespaces` with no known enum to `::tswift_rt::CharacterSet::whitespaces`, when no
  enum of the crate has a case of that name (`lower/foundation.rs`);
- give these expressions types in the type environment;
- treat `CharacterSet` as a non-`Copy` value that runtime calls copy (`foreign_copy`).

A user type named `CharacterSet` shadows the runtime's.

**`components(separatedBy:)`** now takes a `Separator`: any `StrPiece`, as before, or a
`CharacterSet`, which splits on each `Character` whose scalars are all in the set.

**`String(format:)`** is lowered to `ts_format(f, &[ts_format_arg(&a), …])`. Each argument becomes
a `FormatArg` (integer, unsigned, float or text) through the `ToFormatArg` trait. A mismatched or
missing argument stops the program, because C's behavior there is undefined.

**Counting.** Offsets and lengths count `Character`s, as everywhere else in tswift's `String`,
rather than Foundation's UTF-16 code units. This is listed in `differences-from-swift.md`.

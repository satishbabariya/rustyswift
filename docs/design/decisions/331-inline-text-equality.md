# 331: inline the cheap cases of text equality

Every `String` or `Character` `==` ends in `unicode::canonical_eq`. `switch` over
characters and string literal patterns also end there, through `ts_matches`. Before this change,
`canonical_eq` was an out-of-line call that settled unequal bytes by running the NFC quick
check on both sides.

`canonical_eq` is now `#[inline]`. It decides two cases itself:

- equal bytes are equal;
- two strings of scalars below U+0300 with different bytes are unequal, because such strings
  are always NFC (see `is_trivial`).

Everything else goes to `canonical_eq_slow`, which is out of line and does what the old function
did.

These are also `#[inline]`:

- `Character`'s `PartialEq` impls;
- `as_char` and `wholeNumberValue`;
- the ASCII path of `whole_number_value` (its table search stays out of line).

Semantics stay the same: canonical equivalence is still the rule, so `"e\u{301}" == "é"`.

Parser benchmark: callgrind instruction count 3.89 G → 2.37 G (−39%). Wall time, best of 7 runs:
0.335 s → 0.237 s. The Rust baseline is 0.104 s.

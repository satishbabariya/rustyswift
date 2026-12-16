# 328: grapheme fast path for scalars below U+0300

`unicode::next_boundary` now ends a cluster immediately in this case:

- the cluster starts with a scalar below U+0300 (UTF-8 lead byte `< 0xCC`);
- the next scalar is also below U+0300;
- the pair is not CR LF.

The fast path is `#[inline]`. The full rule machine moves to `next_boundary_slow`, which is
`#[inline(never)]`.

Before this, only ASCII took the fast path, so Latin-1 text paid for a table lookup per scalar.
"café", "Straße" and "naïve" are examples of that text.

This is correct because no scalar below U+0300 is Prepend, Extend, SpacingMark, ZWJ,
Regional_Indicator, Hangul or InCB. `is_trivial` already relies on this fact, and the unit tests
check it against the tables. Every rule that keeps two scalars together (GB3, GB6–GB9c,
GB11–GB13) needs one of those categories, or CR LF. Only GB9c, GB11 and GB12/13 look further back
than the previous scalar, and each of them needs the next scalar to be at U+0300 or above. When
the next scalar is at U+0300 or above (a combining mark, for example), the slow path runs, as it
did before.

`Character::from_cluster`, `first_scalar` and the first-scalar classifiers (`isLetter` and its
siblings) are marked `#[inline]`, so `s.filter { $0.isLetter }` compiles to a tight loop.

Callgrind instruction count for wordfreq: 7.66 G → 6.52 G (−15%). Wall time, best of 7 runs:
0.603 s → 0.475 s. The Rust baseline is 0.19 s.

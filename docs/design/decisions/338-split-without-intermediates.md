# 338: split without intermediate collections

String matching (`find_all`) is now a thin wrapper over a new function, `for_each_match`. That
function calls a closure for each match, in order, and stops when the closure returns false. The
matching rules are unchanged: whole clusters, canonical equivalence, and a byte search when both
strings are trivial.

`split(separator:)` uses `split_pieces_where(hay, sep, omit_empty: true)`. It allocates only the
pieces it keeps. Before, it collected the matches, allocated every piece including the empty
ones, and then filtered them into a second `Vec`.

`components(separatedBy:)` keeps its empty pieces, as before.

The results are unchanged. `tests/run/split_pieces` checks empty pieces at both ends and in the
middle, multi-character separators, Latin-1 text, and a separator followed by a combining mark
(which is not a match). Its output is the same on main.

Wordfreq benchmark, compared with main at 421f5c2:

| | before | after |
|---|---|---|
| callgrind instruction count | 7.22 G | 5.84 G (−19%) |
| wall time, best of 5 | 0.581 s | 0.454 s |

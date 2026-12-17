// flags: -D unneeded-copy
// error: unneeded copy of `d`
// error: `d` is lent to a `borrowing` parameter, which cannot change or keep it
// error: unneeded copy of `e`
// error: `e` is not used after this, so it can move instead
// error: remove `copy`
// error: the `unneeded-copy` lint is on
// not-error: unneeded copy of `x`
// The `unneeded-copy` lint: an explicit `copy` lent to a `borrowing` parameter, or made at the
// variable's last use, copies nothing the program needs. `keep(copy x)` is needed: `x` is used
// after it, and `keep` keeps its argument.
struct Doc { var lines: [String] }
func show(_ d: Doc) -> Int { d.lines.count }
func keep(_ d: Doc) -> Doc { d }

let d = Doc(lines: ["a"])
print(show(copy d))
let x = Doc(lines: ["b"])
let e = keep(copy x)
let f = copy e
print(d.lines, x.lines, f.lines)

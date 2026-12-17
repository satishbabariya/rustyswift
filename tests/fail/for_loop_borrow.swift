// flags: --no-implicit-copies
// (the explicit model; with implicit copies this compiles: tests/run/implicit_copies_default.swift)
// error: loop over a borrow to keep the collection
// error: for x in borrow names
// not-error: copy names
let names = ["a", "b"]
for x in names { print(x) }
print(names.count)

// Notes about which runtime trait a method call resolved to (`SwiftSliceOps`), and the
// lowering's extension traits (`__CoreExt_Array_92`) and generated locals, are Rust detail:
// the errors stay, those notes do not.
// error: cannot find value `names` in this scope
// error: expected `Int`, found `Bool`
// not-error: SwiftSliceOps
// not-error: __CoreExt
// not-error: imported here
let numbers = [1, 2, 3]
for (n, name) in zip(numbers, names) {
    print(n, name)
}
let rest = numbers.dropFirst(true)
print(rest)

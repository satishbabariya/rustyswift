# #427: any value is lent to a Rust callee that takes a reference

**Decision.** The rustc-directed borrow of [427-string-as-str.md](427-string-as-str.md) applies to
every unlabeled argument of a Rust call, not only to `String`s: a `PathBuf` (`seen.contains(path)`,
`sizes.get(path)`), a `[UInt8]` or `Vec<UInt8>` (`std.str.from_utf8(bytes)`,
`String.from_utf8_lossy(bytes)`), a Swift Array where a `&[T]` is taken
(`v.extend_from_slice(xs)`), a struct, enum or class of the program (`serde_json.to_string(point)`,
`std.mem.size_of_val(node)`), and a number (`byId.get(1)` on a `HashMap<Int, String>`). This is gap 3
of [rust-std-library.md](../proposals/rust-std-library.md).

**How.** Unchanged from the `String` case: the lowering records every unlabeled argument of a Rust
method, static method or crate function (not `borrow x`/`copy x`/`consume x`, not `&x`, not a
closure) as a candidate (`Lcx::borrow_candidates`); an `E0308`/`E0277` whose suggestion inserts
`&` right before a candidate (`diagnostics::borrow_probe`) makes the driver lower and check the
crate again with it borrowed (`Lcx::borrow_args`, within `MAX_BORROW_ROUNDS`). A program that
type-checks is lowered exactly as before, with no extra pass. A named value the standard library
would otherwise copy (`x.clone()`) is lent as `&x`, without the copy. Lent temporaries
(`seen.contains(PathBuf.from("/a"))`) are recorded for `E0716` as before.

**Why every value, `Copy` ones included.** A borrow only lets the callee read, so it never
changes what the program means, and rustc's suggestion is the exact answer the lowering cannot
compute (it does not see the callee's parameter types). A callee that takes the value
(`names.push(name)`, `map.insert(k, v)`) gets no error and keeps it by value.

**Not `&mut`.** A Rust parameter of type `&mut T` (`file.read_to_string(&mut buf)`) is not lent
implicitly: Swift marks a call that changes an argument with `&` (`file.read_to_string(&buf)`,
`std.io.Read.read_to_string(&file, &buf)`, which already lower to `&mut`), and a mutable borrow
inserted silently would hide that the call changes `buf`. rustc's "consider mutably borrowing"
suggestion now reads "this function changes it: pass `&buf` (an `inout` argument)" (it used to
say "declare it with `var`", which was wrong for a `var`).

**Diagnostics.** When the borrowed program still fails, its errors are shown as they are; the old
"this function takes a borrow: pass `borrow x`" help now only appears for arguments that are not
candidates or in the last round.

# Module-qualified names (#265)

`Swift.min(a, b)`, `Swift.Int` and `Lib.f()` (for an imported library `Lib`) are accepted.
After the files are combined, a pass (`file_private::strip_module_qualifiers`) drops the
qualifier:
- an expression `M.name` becomes the name;
- a type path `M.T` becomes `T`.

`M` is `Swift` or an imported tswift library (a Rust crate's path, `serde_json.Error`, is kept), unless the program declares something with
that name, or an imported library declares a type with it. A library type named like its
module (`Graph.Graph`) keeps its meaning.

The span starts of the rewritten names go into `Lcx::qualified`. `implicit_member_of` never
treats such a name as a member of `self`. So inside a type with a `min` method,
`Swift.min(x, y)` still calls the global function, which is why Swift code writes it.

A qualified name is otherwise the bare name: `Lib.f` finds whatever `f` resolves to in the
program. Two imported libraries with the same public name are not told apart by their
qualifiers.

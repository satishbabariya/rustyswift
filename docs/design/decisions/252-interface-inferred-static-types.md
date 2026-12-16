# Library interfaces carry inferred stored-property types (#252)

A library's interface is sliced from its source. So `public static var table = defaults()`
reached clients without a type, and a client cannot work the type out when the initializer
calls internal code. The client then left the static out silently, and a use failed with an
unrelated rustc error.

**The fix.** The interface now writes the type that the library's own inference found after
each stored property written without one:
`public static var table: [String: Int] = defaults()`.
- The types come from `module::inferred_annotations` over the inferred file. An inferred type
  is the one whose span is the pattern's span.
- They are inserted into the sliced text at the end of the name.
- A static whose type cannot be inferred is already an error in the library build
  ("cannot infer the type of static property").

**Statics outside the type declaration.** Clients now also register the statics declared in
an extension of a public type, and those of a public non-generic enum. Before, only statics
declared in a struct or class body were reachable.

**Not changed.** A public `let` built from literals stays a read-only cell in the library,
not an inlined constant. Clients read the library's one value through the cell, as they do for
public `var`s. Making it a constant would need its initializer in the interface, and the
interface keeps initializers in the library (#241).

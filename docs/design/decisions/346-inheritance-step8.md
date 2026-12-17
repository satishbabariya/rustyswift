# Class inheritance, step 8: docs, cleanup and a robustness sweep (#346)

This is the last step of the class-inheritance plan
(`docs/design/proposals/class-inheritance.md`, section 10).

**Docs.**
- `docs/design/classes.md` section 14 was "Inheritance: not in v1". It now summarizes the
  design as implemented and links each step's decision note. The v1 protocol style is kept as
  the recommended first choice.
- The sections that said every class is final are updated: the summary table, 3.1, 3.2, 5.3,
  15, deviation 4 and the parser checklist.
- The proposal's status is "implemented", with a table of the steps' PRs and notes.
- The book drops "partly supported" and "being completed in steps":
  - the classes reference (the list of shapes that are still errors stays);
  - differences-from-swift;
  - the tutorial.

**The errors' note.** An error for a shape not implemented yet ended with "(class inheritance
is in progress: docs/design/proposals/class-inheritance.md)". It now ends with "(see
"Inheritance" in docs/book/reference/classes.md)", where the user's list of these shapes is.

**Robustness sweep.**
- `rustyswift-fuzz ice` ran for 900 s (seed 7) on a corpus of every inheritance program: the
  `tests/run/inheritance_*` and `tests/fail/inherit_*` programs, the step 7 probes and the
  library packages' sources. It made 18,160 rustyswiftc runs, of which 13,689 parsed and 2,217
  compiled. It found no internal compiler error, panic or hang.
- `rustyswift-fuzz gen` wrote 800 more programs from the same corpus. Their diagnostics were
  searched for the lowering's internal names (`__Class`, `__Fields`, `__part_`, `__self_`,
  `__f_C`). None leaked.
- Hand-written programs covered generic hierarchies, `open` classes subclassed in another module
  (with `Hashable`, `description`, subscripts, casts and `T: Base`), `Equatable` and `Hashable`
  across levels, `required` and failable inits, and a class generic over its own subclass. They
  found two leaks of rustc errors, which are now Swift's errors:
  - a superclass named with the wrong number of type arguments (`class C: A`, `class D<U>:
    A<U, U>`, `class E: B<Int>`). This was E0107 from the generated trait and struct. It is now
    "reference to generic type 'A' requires arguments in <...>", "generic type 'A' specialized
    with too many type parameters (got 2, but expected 1)", or "cannot specialize non-generic
    type 'B'";
  - a class inheriting from its own type parameter (`class H<T>: T`). This was "type parameter
    `T` is only used recursively". It is now "inheritance from non-protocol, non-class type
    'T'".

  Three of these programs are now in `tests/robustness/corpus` (`inherit_*`). The errors are
  tested in `tests/fail/inherit_generic_clause`.

**Found, not about inheritance, filed:**
- #402: the diagnostic for a `Set` of a class that is `Equatable` but not `Hashable`;
- #403: chained subscripts on a class whose subscript returns a class.

# Result builders

**Problem.** Swift's result builders (SE-0289, with SE-0348's `buildPartialBlock`) turn the
statements of a marked closure or body into calls of the builder type's static methods. Swift
does this as a syntactic transform during type checking: the type checker knows which closure
argument goes with which parameter and solves the types of the partial results. RustySwift has no
type checker of its own before rustc; its lowering needs the program as statements it can lower.

**Decision.** The transform is an AST-to-AST pass before the lowering, `result_builders.rs`, run
right after the libraries' interfaces are loaded and before nested types are hoisted (the
builder's name is still written as the program wrote it, and the generated
`HTMLBuilder.buildBlock(…)` calls are then rewritten like any other use of the type).

- **Where a builder applies.** A closure argument for a parameter marked with the builder
  (`func div(@HTMLBuilder _ content: () -> [Node])`, `init(@B rows: (Int) -> [Row])`), including
  trailing closures; the body of a function, method, computed property or `static var` marked with
  it (`@HTMLBuilder var body: [Node] { … }`); and the implementation of a protocol requirement
  marked with it (`protocol View { @ViewBuilder var body: Content { get } }`): a conforming type's
  member of the requirement's name gets the builder unless it is marked with another one, as in
  Swift. An explicit `return` anywhere in the body turns the builder off; on a marked declaration
  that is Swift's warning, "application of result builder 'B' disabled by explicit 'return'
  statement".
- **Which closures are builder closures.** This pass runs before the index exists, so a call is
  resolved by name and argument labels: the callee is every free function and method of that base
  name (and every initializer of a type, for `Type { … }` and `Type.init { … }`) whose parameters
  the arguments match by label (an unlabeled closure may stand for a labeled function parameter,
  with SE-0286's forward scan; parameters with defaults and variadic ones may be left out). The
  closure gets the builder when every matching declaration agrees on it; when overloads disagree,
  it gets none. The parser keeps the attribute on the parameter (`Param::builder`, a type, so
  `@ArrayBuilder<Int>` keeps its arguments; an attribute on a declaration keeps them in
  `Attribute::generic_args`). A builder attribute that names the callee's own generic parameter
  (`func make<T>(@ArrayBuilder<T> …)`) is applied without arguments, `ArrayBuilder.buildBlock(…)`,
  and Rust infers them.
- **The transform** is Swift's:
  - an expression `e` is `let __rbN = B.buildExpression(e)` when the builder has `buildExpression`
    (`try`/`await` stay outermost), else `let __rbN = e`; `let`/`var` declarations stay as they
    are and are not part of the result; `throw` stays;
  - `if` without `else` is `buildOptional(…)` of the branch's block or of `nil`; an `if`/`else if`
    chain and a `switch` put each branch's block in Swift's left-biased balanced tree of
    `buildEither(first:)`/`buildEither(second:)` (the left subtree takes the largest power of two
    below the branch count), and a chain without a final `else` is also wrapped in
    `buildOptional`; `if let`, `if case` and `where` conditions are kept;
  - `for … in` appends each iteration's block to an array and passes it to `buildArray`;
  - `do { … }` without `catch` is one more block;
  - a block is `buildPartialBlock(first:)` then `buildPartialBlock(accumulated:next:)` over its
    partial results when the builder has both and the block is not empty, else
    `buildBlock(…)` (variadic or fixed-arity overloads are chosen by the overload resolution,
    which now prefers a non-variadic overload to an otherwise equal variadic one, as Swift does);
  - the outermost result goes through `buildFinalResult` when the builder has it, and the body
    returns it.
  `buildLimitedAvailability` is accepted and never called: it is for `if #available`, which
  RustySwift does not have.
- **Types of the partial results.** Swift's type checker solves them; here the variables are
  declared without a type (`let __rb1` assigned in every branch) and Rust infers them, which also
  covers builders whose results change type with each component (a view builder's
  `buildBlock<A, B>(_ a: A, _ b: B) -> Pair<A, B>`). The one variable the lowering itself must
  know the type of is the array a loop appends to: it gets `buildArray`'s parameter type, with the
  builder's generic arguments put in, when that type is known.
- **Spans.** Each generated name gets an empty span of its own (the liveness analysis and the
  lowering tell uses apart by span); a generated call has the span of the expression or block it
  stands for, so a type error in a builder method's argument points at the statement.
- **Diagnostics** are Swift's: "closure containing control flow statement cannot be used with
  result builder 'B'" for `guard`, `while`, `repeat`, `break`, `continue`, `defer`, `fallthrough`,
  a labeled statement and `do`/`catch`, with "add 'buildOptional(_:)' to the result builder 'B'
  to add support for 'if' statements without an 'else'" (and the `buildEither` and `buildArray`
  notes) when the builder lacks the method a statement needs; "closure containing a declaration
  cannot be used with result builder 'B'" for a local function or type; "result builder must
  provide at least one static 'buildBlock' method, or both 'buildPartialBlock(first:)' and
  'buildPartialBlock(accumulated:next:)'"; "struct 'S' cannot be used as an attribute" (or
  "unknown attribute 'X'") for a parameter attribute that is not a builder. A builder method that
  does not accept a statement's value is a type error from the overload resolution or rustc.
- **Libraries.** A library's builder, and its functions with builder parameters, are in its
  interface as written; a client applies them to its own closures and declarations. The builder
  attributes on the library's declarations are dropped from its interface's syntax tree before the
  lowering (only the signatures matter there).

**Deviations from Swift.**

- Resolution by name and labels instead of by type: a closure passed to an overload set whose
  members disagree about the builder gets none, and a call whose callee is a closure value or a
  function reference does not apply a builder.
- `buildExpression` overloads are picked by RustySwift's overload resolution, which needs the
  expression's type: a closure parameter whose type comes from a generic parameter
  (`ItemList(products) { p in p.name }` with `row: (Item) -> [HTML]`) may need an annotation
  (`{ (p: Product) in … }`).
- `if #available` does not exist, so `buildLimitedAvailability` is never used.
- A generic `enum` without cases (`enum ArrayBuilder<Element>`, a common way to write a builder)
  is not supported (Rust rejects the unused parameter); write the builder as a `struct`.

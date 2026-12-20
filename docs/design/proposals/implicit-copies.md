# Proposal: implicit copies

**Status:** implemented: option C, steps 1 to 4 of section 4. Step 4 was approved on the
project owner's behalf: implicit copies, borrowed `for` loops and inferred `borrowing`
parameters are on by default, `--no-implicit-copies` (`RUSTYSWIFT_IMPLICIT_COPIES=0`) restores
the explicit model, and the `implicit-copy` lint (allowed by default, `-W implicit-copy`) shows
each copy. See [differences-from-swift.md](../../book/differences-from-swift.md), Part 1, "A
copy is a real copy".

Step 1, the liveness analysis, is implemented: `crates/rustyswiftc/src/liveness.rs`, printed by
`rustyswiftc --emit-implicit-copies` (see "Liveness for implicit copies" in
[DESIGN.md](../../DESIGN.md)). Step 2, the copies, is implemented in `lower/copies.rs`, first behind
`rustyswiftc --implicit-copies` and on by default since step 4; see "Implicit copies" in
DESIGN.md. Step 3 is implemented under the same switch: `for` loops borrow their
sequence (C1), and parameters the function only reads are inferred `borrowing` (C2); see
"Borrowed `for` loops" and "Inferred `borrowing` parameters" in DESIGN.md. PR 8 (C2 across
libraries) is replaced by leaving `public` functions and functions used as values owned, so
interfaces and function values keep the declared conventions.

This document measures what the model costs Swift code, and sets out the options.

## 0. Summary

| Question | Answer |
|---|---|
| How much ownership spelling does Swift code need today? | **340 edits over 7,114 lines of the 15 apps** (one per 21 lines): 169 `copy`, 111 `borrowing`, 53 `for … in borrow`, 6 `Copyable`, 1 other `borrow`. The conformance corpus has 394 over 14,318 lines; 121 of its 233 programs need at least one. |
| What does a Swift programmer hit without them? | With every spelling removed, **all 20 app packages fail** with 221 errors, and **110 of the 120 affected conformance programs fail** with 339 errors. 91% of them are "use of moved value" (E0382), and the rest are moves out of a borrow. These are first-round counts: rustc reports one error per moved value per function, and 24 programs needed a second round. |
| What gets moved? | `String` (31%), structs and enums (21%), class references (19%), `Array` (18%) in the apps. 58% of the moves are call arguments (two thirds of the moves classified). |
| (A) Status quo | Swift code needs about one edit per 20 lines. 52% of the conformance programs and 0 of the 15 apps compile as Swift wrote them. |
| (B) Copy where a moved value is used later | Fixes every measured error except one. Emulated on the conformance corpus, 87 of 88 programs that converged print Swift's output; the one that does not shows that class references need special treatment (section 3.2). **It is slow on its own**: parser bench +19%, a struct argument in a loop 40×. Existing RustySwift code is unaffected, since it has no use after move. |
| (C) B plus inferred borrows for read-only parameters and `for` loops | Same programs compile as under B. Performance matches today's hand-written `borrowing` code, because what C infers is exactly what authors write by hand in the benches. The copies that remain are the ones authors write as `copy` today. |
| (D) A per-file or per-package switch | Best expressed as a lint level (`implicit-copy`: allow, warn or deny) rather than two dialects. With deny, it gives back today's strictness for performance-critical code. |
| Recommendation | **C, with D as a lint**, landed so that B is never on by default without C. About 10 PRs (section 4). |

## 1. Measurements

### 1.1 Method

The ownership spellings were counted in each source: `copy x`, `borrowing T`, `consuming T`,
`consume x`, `for x in borrow xs`, other `borrow x`, and `Copyable` in an inheritance list.
Comments and string literals were skipped. Then every spelling was removed, which turns the
source into the plain Swift that a Swift programmer would write. The stripped sources were
compiled and the errors classified by rustc code:

| Kind | Code |
|---|---|
| use after move | E0382 |
| move while borrowed | E0505 |
| move out of a borrow | E0507, and E0308 "found `borrowing`" |
| needs `Copyable` | E0277 on `Copyable` |

A client app (json, planner, shop, statcli, buildbot) was compiled against its library's
original, unstripped source, so each error is counted once.

The scripts are not committed; they were throwaway regex tools. The counts can be reproduced with
`grep -cE '\bcopy |\bborrowing |\bin borrow '` to within a few percent.

Two caveats:
- The counts are a **lower bound** for errors. rustc reports the first move of each value per
  function, and fixing it can reveal the next.
- The older apps (adventure to statcli) were written rustyswift-first. The round-2 apps (scenegraph,
  bank, treelang, eventbus, warehouse, pipekit and buildbot) were written as Swift first and then
  ported. They needed fewer edits (one per 31 lines, against one per 18), but every one of them still
  fails to compile as plain Swift.

### 1.2 The apps

| App | Lines | `copy` | `borrowing` | `for … in borrow` | other `borrow` | `Copyable` | Total | Errors when stripped |
|---|---|---|---|---|---|---|---|---|
| adventure | 358 | 18 | 5 | 0 | 0 | 0 | 23 | 10 |
| bank | 383 | 6 | 3 | 0 | 0 | 1 | 10 | 7 |
| buildbot | 239 | 3 | 2 | 2 | 0 | 0 | 7 | 5 |
| commerce (library) | 376 | 16 | 12 | 8 | 0 | 0 | 36 | 12 |
| eventbus | 339 | 16 | 0 | 1 | 0 | 0 | 17 | 16 |
| graphkit (library) | 155 | 12 | 2 | 2 | 0 | 0 | 16 | 7 |
| json | 179 | 10 | 3 | 2 | 0 | 0 | 15 | 8 |
| jsonkit (library) | 475 | 10 | 9 | 2 | 0 | 0 | 21 | 4 |
| ledger | 326 | 6 | 5 | 0 | 0 | 1 | 12 | 6 |
| markdown | 408 | 2 | 16 | 6 | 1 | 0 | 25 | 18 |
| minilang | 750 | 19 | 9 | 4 | 0 | 0 | 32 | 27 |
| numerics (library) | 304 | 7 | 1 | 5 | 0 | 0 | 13 | 9 |
| pipekit (library) | 227 | 6 | 0 | 3 | 0 | 0 | 9 | 4 |
| planner | 312 | 17 | 12 | 14 | 0 | 0 | 43 | 21 |
| regex | 529 | 3 | 10 | 1 | 0 | 0 | 14 | 19 |
| scenegraph | 440 | 0 | 4 | 0 | 0 | 3 | 7 | 12 |
| shop | 118 | 2 | 2 | 0 | 0 | 0 | 4 | 3 |
| statcli | 221 | 0 | 1 | 0 | 0 | 0 | 1 | 1 |
| treelang | 624 | 10 | 6 | 1 | 0 | 0 | 17 | 17 |
| warehouse | 351 | 6 | 9 | 2 | 0 | 1 | 18 | 15 |
| **Total** | **7,114** | **169** | **111** | **53** | **1** | **6** | **340** | **221** |

`consuming` and `consume` were never needed.

The 221 errors break down as:

| Kind | Count |
|---|---|
| use after move | 207 |
| move out of a borrow | 10 |
| move while borrowed | 3 |
| needs `Copyable` (a `Collection` `Index` type in warehouse) | 1 |

A typical Swift-first function, from planner:

```swift
// Swift
func buildGraph(_ targets: [Target]) -> Graph<String> {
    var g = Graph<String>()
    for t in targets {
        g.add(t.name)
        for d in t.deps { g.connect(t.name, d) }
    }
    return g
}

// rustyswift today
func buildGraph(_ targets: borrowing [Target]) -> Graph<String> {
    var g = Graph<String>()
    for t in borrow targets {
        g.add(copy t.name)
        for d in borrow t.deps { g.connect(copy t.name, copy d) }
    }
    return g
}
```

The rustyswift version has six edits in five lines. Each edit answers a question Swift never asks:
- Does the callee keep the array? If not, `borrowing`.
- Is `targets` used after the loop? If so, `in borrow`.
- Is `t.name` used again? If so, `copy`.

### 1.3 What is moved, and where

The type of the moved value, for the apps and for the conformance corpus:

| Type | Apps | Conformance |
|---|---|---|
| `String` | 69 | 74 |
| struct or enum | 46 | 93 |
| class reference | 43 | 67 |
| `Array` | 39 | 70 |
| `Optional` | 8 | 8 |
| `Set` | 8 | 0 |
| `Dictionary` | 6 | 12 |
| generic parameter | 0 | 14 |
| closure | 1 | 1 |

Where the move happens:

| Move site | Apps | Conformance |
|---|---|---|
| call argument | 128 (12 of them in a loop) | 155 (12 in a loop) |
| `for` loop over the value | 18 | 22 |
| out of a borrowed place (`self.field`, a `borrowing` parameter, an element) | 10 | 33 |
| `let`/`var` binding | 6 | 26 |
| method receiver, stored, loop body | 8 | 11 |
| other expression | 23 | 53 |
| not classified | 27 | 39 |

Of the call-argument moves that are E0382 in the apps:
- 131 pass to an ordinary function or method;
- 9 pass to an initializer or enum case, which store the value;
- 5 pass to a storing method (`append`, `add`, `define`, `subscribe`).

The callee keeps the value in only about one case in ten. In the rest, a borrow would do.

### 1.4 The conformance corpus

Each of the 233 programs in `tests/conformance` is valid Swift, checked against the output Swift
produces.

| | Programs | Lines | `copy` | `borrowing` | `consuming` |
|---|---|---|---|---|---|
| all | 233 | 14,318 | 317 | 74 | 3 |
| with at least one spelling | 121 | | | | |

With every spelling removed, 120 files change:
- 10 still compile, because their spellings were not needed;
- **110 fail with 339 errors**: 305 use after move, 33 move out of a borrow, and 1 move while
  borrowed.

So under the status quo, 122 of 233 programs (52%) compile as Swift wrote them.

### 1.5 The benchmarks

The 11 benches in `tests/bench` were written for speed, and they have few spellings:

| Bench | Spellings |
|---|---|
| parser | `borrowing` ×2, `for … in borrow` ×2 |
| spectralnorm | `borrowing` ×3 |
| nbody | `borrowing` ×1, `for … in borrow` ×1 |
| sorting, seqext, actors | `copy` ×1 each |
| binarytrees, fannkuch, graph, interpolation, wordfreq | none |

## 2. Options

**(A) Status quo.** Values move, `copy` is explicit, parameters are owned, `for` consumes.

**(B) Implicit copy before a later use.** Ownership stays as it is, but a move of a variable that
is used again later becomes a copy. The compiler inserts `copy` at every move that is not the last
use, so a value moves only at its last use. A move out of a borrowed place (`self.name` in a
non-mutating method, an element of a borrowed array) is also a copy. This is Swift's observable
semantics: Swift copies a value (logically) whenever it is used after being passed on. The
difference is the cost of the copy: a `Vec`/`String` clone, against Swift's reference-count
increment with copy-on-write.

**(C) B plus inferred borrows.**
- **C1, `for` loops.** `for x in xs` borrows `xs` when `xs` is used again later, or is not owned
  (a property, a borrowed parameter), and the loop body does not change `xs`.
- **C2, parameters.** A parameter with the default convention that the body only reads is lowered
  as `&T`, as if it were declared `borrowing`. "Only reads" means it is never stored, returned,
  captured by an escaping closure, passed to an owned parameter, or consumed.
- **C3, `let` bindings** (`let y = x` borrowing `x`). Not proposed: there are few sites (6 in the
  apps), and B's copy is correct there.
- **C4, `Copyable` for plain structs.** A struct or enum whose stored fields are all `Copyable` is
  `Copyable` without the annotation. This is optional.

**(D) A switch.** One of these:
- a per-file or per-package mode that chooses between A and B/C;
- better, a lint `implicit-copy` (allow by default; warn or deny per file or package) that reports
  every copy B inserts.

**Not proposed: (E) copy-on-write collections.** Lowering `Array`/`String`/`Dictionary` to
reference-counted COW buffers (Swift's representation) would make B's copies O(1). It is out of
scope here:
- it gives up `Vec`/`String` layout and the fast paths the benches depend on (#372 kept them
  deliberately);
- it adds a reference count to every collection;
- it changes interop with Rust code.

## 3. The options in detail

### 3.1 (A) Status quo

**Swift code that compiles unchanged.** Code that never uses a non-`Copyable` value after passing
it on, never loops twice over the same collection, and never reads a stored `String` into a call.
That is 52% of the conformance corpus and none of the apps.

**Performance.** Every copy is visible, and none is hidden. Code is as fast as the author made it.

**Errors.** One error for about every 30 lines of Swift (221 in 7,114 lines). The fix is local:
the diagnostic names the move and suggests `copy` or `borrowing`. But the programmer has to answer
Rust's questions (section 1.2), and the answers form a chain: adding `borrowing` to a parameter
turns its moves into "move out of a borrow" errors in the body.

**Effort.** None.

### 3.2 (B) Implicit copies before a later use

**What changes.** For every binding with the default convention (a `let`/`var`, a default-convention
parameter, a pattern binding), a liveness pass finds the uses that move the value:
- a by-value argument;
- a binding;
- a `return`;
- a store into a property, an element or an enum payload;
- a `for` loop;
- a `consuming` method receiver.

A move followed by another use on some path, or a move inside a loop whose next iteration uses
the value, gets `copy`. A move out of a place the function does not own (a property read through
`self` in a non-`mutating` method, a `borrowing` parameter's field, a borrowed loop element) also
gets `copy`.

**Emulation.** B was emulated on the 110 failing conformance programs by applying rustc's own
"pass a copy" suggestion at each move it reports, then recompiling until the program compiled (up
to 4 rounds). rustc's suggestion is a move followed by a later use, which is exactly B's rule.

| Result | Programs |
|---|---|
| compiled | 88 (64 after one round, 19 after two, 5 after three or four) |
| …and printed Swift's output | 87 of the 88 |
| …with the copies at exactly the positions the hand-written source has them | 33 of the 88 |
| stopped, because rustc gave no textual suggestion for the move | 22 |

The 22 that stopped are moves that B covers by construction, but for which rustc has no
"insert `copy` here" fix-it:
- `if let x = optional` (the optional is used afterwards);
- `switch self` in a non-consuming method;
- captures moved into a `Task` or a closure;
- class references, where RustySwift's diagnostic suggests `borrowing` instead.

The 88 converged programs got 225 `copy` and 21 `for … in borrow` (which rustc suggests for
loops). Their hand-written sources have 223 `copy` and 65 `borrowing`. So B inserts about as many
copies as people write by hand. The difference is that it replaces every `borrowing` parameter
with a copy at the call site.

**The program that differs (148_observer_weak_box).** This is the important semantic point. In
Swift:

```swift
var temp: Logger? = Logger("temp")
subject.attach(temp!)      // subject keeps a weak reference
subject.emit("start")      // Swift: temp receives "start"
temp = nil                 // Swift: temp's deinit runs here
```

Under B, `attach(temp!)` is the last read of `temp`, so the reference moves into the call. The only
remaining reference is weak, so the object is freed at once, before `emit`. Swift keeps the object
alive until `temp = nil`. Swift 5.7 made this "lexical lifetime" the rule whenever a `deinit` or
weak reference could observe it.

So for class references (and actors, which are classes), B must **copy at every move from a named
variable, last use included**, and let the variable's own reference end at its scope or
reassignment. A copy is an `Rc` increment, and the measured cost is nil (below). For value types,
moving at last use is invisible, since a value has no identity and no `deinit`.

*As implemented:* a capture by a `move` closure (a task body, an escaping closure) at its last
use is the same case, and a value that holds class references (an array of objects, a struct
that stores one) can observe it too: the closure would take the variable's references and drop
them when it ends, a task when it finishes. The variable keeps a copy until its scope ends when
the end of the objects' lives can be observed: a class with a `deinit`, or any class in a program
that writes `weak` or `unowned` (`lower/copies.rs`, `lifetime_observable`). Other captures still
move, so such programs lower as before. Conformance program 274,
`tests/threads/capture_lifetimes.swift`.

**Swift code that compiles unchanged.** All 221 app errors but one (the `Collection` `Index`
`Copyable` requirement, which needs C4). All 339 conformance errors. In the emulation, 88 of 110
programs converged using rustc's suggestions alone. The rest need copies at positions B's pass
covers.

**Performance.** Code that compiles today is **unchanged**: it has no use after move, so B inserts
nothing. All 11 benches, the apps and the conformance programs produce the same Rust.

Swift-style code pays a deep copy wherever Swift pays a reference-count increment. Each bench was
measured with its spellings stripped and B's copies inserted, against the bench as it is (best of
9 runs, release build):

| Bench | Today | Under B | Change |
|---|---|---|---|
| parser | 0.181 s | 0.215 s | **+19%** (the token source strings are copied per call) |
| spectralnorm | 0.376 s | 0.397 s | +6% (a 3,000-element vector copied per call) |
| nbody | 0.733 s | 0.704 s | noise |
| sorting, seqext, actors | | | 0% (B inserts the same single `copy` the bench has) |
| the other 5 | | | 0% (no spellings) |

Microbenchmarks of the common shape, "pass a value to a read-only helper in a loop, and use it
afterwards" (best of 5 runs, release build):

| Pattern | Borrowed (today, and C) | Copied (B) | Ratio |
|---|---|---|---|
| `mean(data)` over 1,000 `Double`s, 500,000 calls | 0.246 s | 0.346 s | 1.4× |
| `vowels(text)` over a 500-character `String`, 200,000 calls | 0.962 s | 1.846 s | 1.9× |
| `total(order)`, where an order holds a `String` and 10 items each with a `String`; 400,000 calls | 0.005 s | 0.209 s | **~40×** |
| `bump(counter)`, a class reference; 50 M calls | 0.003 s | 0.003 s | 1× |

The cost is proportional to the size of the copied value and to the number of heap allocations in
it. That makes nested structs of strings the worst case, and they are common in business code (the
apps' `Order`, `Account`, `Target`). **B alone would be a performance trap for exactly the Swift
code it is meant to admit.**

**How errors change.**
- Use after move, move while borrowed, and move out of a borrow disappear for default-convention
  bindings. That is 220 of 221 in the apps and 339 of 339 in the corpus.
- They remain, unchanged, for:
  - `~Copyable` types, which have no `Clone`, so there is nothing to insert;
  - explicitly `borrowing` and `consuming` parameters. SE-0377 says these are "no implicit copy"
    bindings in Swift too, so this matches Swift;
  - non-escaping closure parameters (`impl FnMut`), which cannot be cloned. Swift cannot store
    these either;
  - after an explicit `consume x`.
- Exclusivity errors are unchanged.
- The new failure mode is silent: an O(n) copy in a hot loop. That needs the lint from D and an
  editor hint (section 3.5).

**Interaction with other features.**

| Feature | Under B |
|---|---|
| `copy x` | Still valid, and redundant where B would insert it. No warning: it is Swift syntax. |
| `consume x` | The way to force a move, as in Swift. |
| `borrowing` / `consuming` parameters | No implicit copies of them, as SE-0377 specifies. |
| `~Copyable` | Never implicitly copied, so behaviour and errors are unchanged. Matches Swift. |
| `Copyable` | Unchanged: lowers to Rust `Copy`, so no copy is ever inserted for these types. |
| classes, actors | Copy (an `Rc` increment) at every move from a variable, including the last, for Swift's lexical lifetimes. |
| generics | `T` is already `Clone`, so every copy is possible. |
| closures | Stored closures (`Rc<dyn Fn>`) copy as an `Rc` increment. Captures are already copied. |
| `inout` | Unchanged. An `inout` parameter is a place, not a binding. A move out of it is a move out of a borrow, so it gets a copy. |
| async | A value captured by a `Task` closure and used afterwards gets a copy, as a `Sendable` capture does in Swift. |

**Effort.** Five PRs:

1. A liveness analysis over the RustySwift AST in `lower/`, covering:
   - locals, parameters, and `self` fields in non-mutating methods;
   - branches, `guard`, `switch`, loops, `defer` and closures.

   It produces the set of moves that are not last uses. No output changes. It is tested against the
   110 conformance programs: the copies it predicts must make each program compile.
2. Insert the copies for locals and parameters (call arguments, bindings, returns, stores, `for`),
   behind an opt-in flag. Class references are copied at every move. The conformance programs
   are run stripped.
3. Moves out of borrowed places: `self.field`, a borrowed element, and `if let`/`switch` over a
   non-owned value.
4. Loops (the value moved in the previous iteration) and captures into escaping closures and
   `Task`s.
5. Docs, and turning it on by default. Only after C2 has landed (section 4).

### 3.3 (C) B plus inferred borrows

**What changes.**

**C1** lowers `for x in xs` as `for x in borrow xs` when `xs` is used again, or is not owned, and
the body does not change `xs`. When the body changes `xs`, it iterates a copy, which is Swift's
semantics. The element is then a borrow, so a move of the element in the body gets a B copy.

**C2** infers each parameter's convention from the function body. It starts from "borrowed" and
marks a parameter "owned" when the body:
- stores it;
- returns it;
- captures it in an escaping closure;
- consumes it;
- passes it to an owned parameter, including one whose convention was itself inferred.

The result is a fixed point over the call graph. It does not apply to:
- explicit `borrowing`/`consuming`/`inout` parameters;
- initializers, whose parameters are owned, as in Swift: an `init` stores its arguments;
- protocol requirements and their witnesses, whose signature the protocol fixes. They keep the
  owned default; their bodies still get B's copies;
- a function used as a function value (`xs.map(f)`). It gets a shim with owned parameters.

C2 is safe for the caller in both directions:
- A borrowed parameter takes `&x`, which needs no copy.
- An owned parameter takes `x` at its last use and `copy x` before it (B).

A library records the inferred conventions in its interface. Its clients are compiled against that
interface, as they are today against its signatures.

**C4** (optional) derives `Copyable` for a struct or enum whose fields are all `Copyable`. It is
not inferred for `public` types of a library, because that would make a type's `Copy`-ness an API
promise that a field change could break; those keep the explicit annotation. C4 removes the 6
`Copyable` edits and the warehouse `Index` error.

**Swift code that compiles unchanged.** The same as B: C changes cost, not acceptance.

**Performance.** C infers exactly the spellings the benches have by hand:
- parser: 2 `borrowing` parameters and 2 `for … in borrow`;
- spectralnorm: 3 `borrowing` parameters;
- nbody: 1 `borrowing` parameter and 1 `for … in borrow`.

The stripped benches compiled under C therefore produce the Rust they produce today, and the
regressions in section 3.2 go away:

| | parser | spectralnorm | `mean` | `vowels` | `total(order)` |
|---|---|---|---|---|---|
| change against today | 0% | 0% | 1.0× | 1.0× | 1.0× |

The copies that remain are where a value is both kept by the callee and used again by the caller.
In the 88 emulated conformance programs, B inserted 225 copies where authors wrote 223 by hand, so
the residual is the set of copies RustySwift authors already accept. The cost stays where RustySwift
differs from Swift: such a copy is O(n), against Swift's O(1) copy-on-write. Example:
`g.add(t.name)` in section 1.2 clones a string under C, as `copy t.name` does today.

**How errors change.** As in B, plus one new kind. An inferred borrow can conflict with a mutation:
`process(xs, &xs)`, or a loop whose body changes the collection. C avoids this by choosing a copy
when it sees the conflict within the function. A conflict it cannot see becomes rustc's
"cannot borrow as mutable because it is also borrowed", which needs its own message: "this
parameter is borrowed because the function only reads it; pass `copy x`".

**Interaction with other features.**

| Feature | Under C |
|---|---|
| explicit `borrowing` | Means "always borrow", even if the body would infer owned. A body that moves it is an error, as in SE-0377. |
| explicit `consuming` | Means "always owned". |
| `~Copyable` | Parameters are inferred the same way. A body that moves a `~Copyable` parameter makes it owned, so the caller must give up the value. That is Swift's rule. |
| classes, actors | A borrowed class reference is `&Rc<C>`, which saves a reference-count increment. |
| generics | Inference works per generic function. A protocol requirement keeps its declared convention. |
| IDE | Hover shows the inferred convention (`borrowing (inferred)`), and an inlay hint marks each inserted `copy`. |

**Effort.** Four PRs, on top of B's five:

6. C1: `for` loop borrows.
7. C2: parameter inference within one crate. Library interfaces keep the declared conventions.
8. C2 across libraries: record the conventions in the interface, and add the function-value shims.
9. C4, optional.

### 3.4 (D) A switch

As a **dialect switch** (`ownership = "explicit"` or `"swift"` in `rustyswift.toml`, or a file
attribute), two languages would share one syntax:
- every doc example would have to say which mode it is in;
- a reader could not tell from a call whether it copies.

The generated Rust is compatible either way, so libraries would mix freely. That is the only point
in its favour.

As a **lint**, `implicit-copy`, the language stays the same and the switch only reports:

| Level | Effect |
|---|---|
| `allow` (default) | Copies are inserted silently. |
| `warn` | Every inserted copy of a non-`Copyable`, non-class value is a warning naming the type, with a fix-it to write `copy`, `borrowing` or `in borrow` (today's spellings). |
| `deny` | Gives back today's model exactly. Each inserted copy is an error with the same fix-its. A file or package that wants every copy visible opts in. |

A finer default could warn only for copies inside a loop. Those are the ones that cost the 19% and
the 40× in section 3.2.

**Effort.** One PR (10), after B's PR 2. The diagnostic text already exists: today's errors
suggest `copy` and `borrowing`.

### 3.5 Things that do not change under any option

- `Copyable` value types lower to Rust `Copy`, and class references are `Rc`.
- Exclusivity is checked at compile time.
- `copy` is a deep copy. Only option E would change that.
- The other Part 1 differences in [differences-from-swift.md](../../book/differences-from-swift.md).

## 4. Recommendation

Adopt **C (B with inferred `for` and parameter borrows), with D as the `implicit-copy` lint**.
Keep every ownership spelling valid. Order the PRs so that the implicit copies are never on by
default without the inference:

| Step | PRs | Default behaviour after the step |
|---|---|---|
| 1 | liveness analysis (1) | unchanged |
| 2 | copies behind an opt-in flag (2, 3, 4) | unchanged; the stripped conformance corpus runs as a test |
| 3 | `for` and parameter inference (6, 7, 8) | unchanged |
| 4 | the lint (10) and docs, then turn it on (5) | Swift code compiles; code written for RustySwift today produces the same Rust |
| 5 | optional: `Copyable` inference (9) | |

Reasons:
- **The burden is real and uniform.** One edit per 20 lines in every app. 48% of the corpus and
  every app fail as Swift wrote them. Nearly all of these are use-after-move errors that Swift's
  semantics define away.
- **B fixes acceptance, and C fixes cost.** B alone admits 220 of 221 app errors and all 339 corpus
  errors, but regresses Swift-style code by up to 40×. C infers what authors write by hand today,
  so the measured Swift-style code matches today's hand-written speed. Existing RustySwift code does
  not change at all under either: it has no use after move to fix.
- **It keeps the reasons for the original decision.** There is still no reference counting on
  values and no garbage collector. Every copy is still an explicit `clone()` in the generated
  Rust, and rustc still checks the result. The copies stop being visible in the source by default,
  and the lint and editor hints make them visible again on demand.
- **It matches Swift where Swift is strict.** `borrowing`, `consuming`, `consume` and `~Copyable`
  keep SE-0377 and SE-0390 semantics, with no implicit copies. What RustySwift adds over Swift stays
  available as a lint level.

What stays different from Swift is the cost of a copy that remains: O(n), not copy-on-write.
[differences-from-swift.md](../../book/differences-from-swift.md) would describe that in place of
today's "Values move; copies are explicit", "Parameters are owned by default" and
"`for x in xs` consumes `xs`".

If the decision is to keep A, two cheap improvements stand on their own:
- the `implicit-copy` diagnostics' fix-its (they exist);
- C4 (`Copyable` inference), which removes the `Index` requirement and the `Copyable` edits
  without changing the model.

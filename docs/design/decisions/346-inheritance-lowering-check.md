# The lowering identity check decides "uses inheritance" from the source (#346)

`tests/lowering/same_as_base.sh` compares the lowering of every program by the base revision's
compiler and by the new one, and skips programs that use inheritance. Step 1 decided that from
the diagnostics of either compiler, because the base compiler rejected every use of inheritance.

Since steps 2 to 4 landed, the base compiler accepts most hierarchies, so a hierarchy without
`override` produced no such diagnostic and was compared. Step 5 changed the lowering of eight of
them (new `ts_cast` methods), which made the check fail on programs it was never meant to cover.
Step 5 (#377) then also skipped a program whose new lowering has a dispatch trait (`__Class`).
That works for them, but it would also skip a plain-class program that a bug made the new compiler lower as a
hierarchy: the regression the check exists to catch.

**Decision.** A program uses inheritance when its source, with comments and string literals
removed:
- declares a class whose inheritance clause starts with a class declared in the same file
  (`class Dog: Animal`, `class Box<T>: Base`); or
- uses `override` or `open` as a modifier (followed by a declaration keyword or another
  modifier), or `super.` / `super[` (not preceded by `.`, so a method named `super` is not one).

The base compiler's diagnostics about inheritance still mark a program, which keeps the `fail`
tests whose base output reports an inheritance error. The new compiler's output is never used.

The source test is textual, so a program can be skipped without using inheritance. Over the
current corpus it selects 24 programs, every one a hierarchy or a test of inheritance errors
(the base diagnostics add one more). Against the base before step 5 (`b179aec`), the check
reports 660 identical and 0 differ. Identifiers named `open`, `override` or `super` (enum cases, methods) are not selected.

**Follow-up.** The base compiler's diagnostics are now read only from their message lines
(`error: …`, `warning: …`). Before, the whole base output was searched. That output includes
rustc's source excerpts, so any program with a diagnostic quoting `final class` or `override`
was skipped. Found with #391's test, whose lowering changed although the check reported
0 differ.

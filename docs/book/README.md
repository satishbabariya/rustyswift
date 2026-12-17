# The RustySwift book

RustySwift is a language with Swift's syntax and Rust's semantics: values move, borrows are checked,
and there is no garbage collector and no ARC. `rustyswiftc` is a frontend inside rustc, so a RustySwift
program is type-checked, borrow-checked and compiled by rustc.

This book is the user documentation. It is plain Markdown; [SUMMARY.md](SUMMARY.md) is laid out so
that [mdBook](https://rust-lang.github.io/mdBook/) can render it, but nothing here needs mdBook.

- **[Tutorial](tutorial.md)**: a guided tour for Swift developers, then one for Rust developers.
- **[Language reference](reference/README.md)**: one chapter per part of the language.
- **[Differences from Swift](differences-from-swift.md)**: every known difference, and why.
- **[FAQ](faq.md)**.

The design decisions behind the language are recorded in [docs/DESIGN.md](../DESIGN.md), and the
plan in [docs/ROADMAP.md](../ROADMAP.md).

## Status

RustySwift is a research prototype. The book describes the language as it is implemented today.
Features that are planned but not implemented are marked as such, with a link to their issue.

## Every example is tested

Every `swift` code block in this book is a complete program. `tests/docs/run.sh` compiles each one
with the current compiler, runs it, and compares what it prints with the `output` block that
follows it:

| block | the doc test checks that it… |
|---|---|
| ` ```swift ` | compiles, exits with status 0, and prints the following ` ```output ` block exactly (if there is one) |
| ` ```swift,fail ` | does not compile; each line of a following ` ```error ` block appears in the compiler's output |
| ` ```swift,trap ` | compiles and then stops with a runtime trap; each line of a following ` ```trap ` block appears in the trap message |
| ` ```swift,ignore ` | is skipped. Used only for planned features, which the text labels as planned |

Run it from the repository root:

```console
$ tests/docs/run.sh              # all chapters
$ tests/docs/run.sh ownership    # only samples whose "chapter.md:line" contains "ownership"
```

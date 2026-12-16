# Run tests

`tests/run.sh` compiles every `*.tswift` here, runs it and compares its output with the `.out`
file next to it (a `// trap: <text>` line expects a runtime trap instead). Each file in
`tests/fail` must fail to compile with every `// error: <text>` in its diagnostics.

**Expected output.** No Swift toolchain is available to this project's CI or contributors yet
(#5), so a `.out` file is what Swift prints *as worked out by hand* from Swift's semantics, not a
recorded `swift` run. The class-inheritance tests (`inheritance_*.tswift`) say so in their first
line. When a Swift toolchain is available, these outputs are the first to check against it.

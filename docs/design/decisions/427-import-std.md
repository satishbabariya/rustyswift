# #427: `import std.<path>`

**Decision.** `import std.<module>` and `import core.<module>` bring a module's public items into
the file's scope; `import std.<module>.<Item>` brings one item. Swift core names win over imported
ones (design: [rust-std-library.md](../proposals/rust-std-library.md), sections 1 and 2).

**Lowering** (`Lcx::std_import`, `lower/item.rs`):

- `import std.collections` → `#[allow(unused_imports)] use ::std::collections::*;`. A path is a
  module when it has two segments or is in `STD_MODULES` (std's nested modules, such as
  `sync.mpsc`); otherwise it is one item: `use ::std::collections::BTreeMap;`.
  `tests/run/import_std_modules.swift` imports every `STD_MODULES` entry, so a module that a
  toolchain update removes fails the gate.
- Core types and protocols already lower to absolute paths (`::std::result::Result`), so a glob
  cannot change them. The core free functions (`max`, `swap`, `zip`, …: `CORE_FUNCTIONS`) come
  from the runtime prelude's glob, and two globs that export one name are ambiguous in Rust. So
  the first std glob in a source file also emits `use ::rustyswift_rt::prelude::max;` and so on,
  for each core function the program does not declare. Explicit imports beat globs. The `use`s
  sit at the import's span, so a multi-file module's per-file Rust modules each get their own.
- `import std.mem.swap`, an item with a core name, is an error that says to call it by its path.
  `import std` alone is an error, and `import alloc.<path>` says to import `std.<path>` (`alloc`
  needs an `extern crate` and std re-exports it).

**Deviation from Swift.** None: Swift has no `std` module.

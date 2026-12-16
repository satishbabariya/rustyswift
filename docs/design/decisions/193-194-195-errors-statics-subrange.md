# #193, #194, #195 — `any Error` text; optional statics; subrange removal and replacement

## #193 — printing an error held as `any Error`

**Decision.** An error type without its own `description` gets
`impl Display` = `::tswift_rt::SwiftDescription::description(self)` (it used Rust `Debug`
before), so `print(error)` shows `Oops(code: 1, msg: "x")` like Swift. Types that cannot have a
`SwiftDescription` impl keep the `Debug` text; `CustomStringConvertible` errors use their
`description` as before.

## #194 — `Color.fav == .green` for an unannotated optional static

**Decision.** The stored-property inference pass (#124) now also annotates stored statics on
structs, classes, enums and extensions whose type the environment can tell
(`static let fav = Color(rawValue: 2)` → `Color?`). Their type is then known wherever they are
read, so comparisons with an implicit member resolve like they do for locals.

## #195 — `removeSubrange(_:)`, `replaceSubrange(_:with:)` on Array

**Runtime.** `SwiftArray::removeSubrange` (`Vec::drain`) and `replaceSubrange___with`
(`Vec::splice`), taking any `Range`/`ClosedRange`/one-sided range of indices. A range outside
the array traps (`Fatal error: Array index is out of range`).

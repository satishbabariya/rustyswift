let document = """
# The rustyswift *Guide*

rustyswift is **Swift syntax** with Rust semantics.
Values move; use `copy x` for a copy.

## Getting started

1. Install the toolchain
2. Run `rustyswift build`
3. Read the [book](https://example.com/book?a=1&b=2)

## Getting started

Duplicate headings get unique anchors.

### Ownership & borrowing

> Values have **one** owner.
> - moves are explicit
> - copies are *visible*
>
> See the reference.

- A list item
  that continues here
- An item with `code <tags>`
- Nested:
  - inner one
  - inner two

```swift
let a = [1, 2, 3]
let b = a // moved
if a < b && b > a { }
```

---

Edge cases: a lone * star, a lone ** pair, \\*escaped\\*,
an image ![logo](logo.png), [broken link](no-close and a trailing `tick.

* star bullet
* second **bold *nested em* inside**

***

#Not a heading
####### too deep
"""

var parser = BlockParser(document)
let blocks = parser.parse()
let writer = HTMLWriter()
writer.write(all: blocks)
print(writer.html)
print("")
print("<!-- table of contents -->")
print(writer.tableOfContents())
print("")
var counts: [String: Int] = [:]
func tally(_ bs: borrowing [Block]) {
    for b in borrow bs {
        switch b {
        case .heading: counts["heading", default: 0] += 1
        case .paragraph: counts["paragraph", default: 0] += 1
        case .code: counts["code", default: 0] += 1
        case .quote(let inner):
            counts["quote", default: 0] += 1
            tally(inner)
        case .list(_, let items):
            counts["list", default: 0] += 1
            for item in items { tally(item) }
        case .rule: counts["rule", default: 0] += 1
        }
    }
}
tally(blocks)
print("blocks: " + counts.keys.sorted().map { "\($0)=\(counts[$0]!)" }.joined(separator: " "))
print("slugs:", ["Hello, World!", "  spaced   out  ", "C++ & Rust", "2024 Plan"].map { slug($0) })

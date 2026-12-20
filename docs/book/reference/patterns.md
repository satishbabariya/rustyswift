# Patterns

Patterns appear after `case` in a `switch`, in `if case`, `guard case` and `for case`, in `catch`
clauses, and on the left of `let`/`var` and `for … in`. They lower to Rust patterns, with a guard
where Swift's matching is richer than Rust's (string and range matching).

## Wildcard and bindings

`_` matches anything and binds nothing. `let x` (or `var x`) matches anything and binds it. In a
`case`, `let` can be written once in front of the whole pattern: `case let .rect(w, h)` is the same
as `case .rect(let w, let h)`.

**A bare identifier in a pattern is an error.** In Rust, a bare name in a pattern is a new binding
that matches everything, which silently turns a comparison into a catch-all. RustySwift rejects it:
write `let x` to bind, or `.x` for an enum case.

```swift,fail
let expected = 5
let n = 3
switch n {
case expected: print("as expected")
default: print("unexpected")
}
```

```error
bare identifier `expected` in a pattern
write `let expected` to bind a new value, or `.expected` for an enum case
```

To compare against a variable, bind and test it in a `where` clause:

```swift
let expected = 5
let n = 5
switch n {
case let x where x == expected: print("as expected")
default: print("unexpected")
}
```

```output
as expected
```

## Tuple patterns

```swift
let point = (3, 0)
switch point {
case (0, 0): print("origin")
case (_, 0): print("on the x axis")
case (0, _): print("on the y axis")
case let (x, y) where x == y: print("diagonal")
default: print("somewhere else")
}
let (a, b) = (1, "one")
print(a, b)
```

```output
on the x axis
1 one
```

## Enum case patterns

`.case`, `.case(subpatterns)`, or `Type.case(…)`. Labels may be repeated (`.circle(radius: let r)`)
or left out (`.circle(let r)`).

```swift
enum Shape {
    case circle(radius: Double)
    case rect(w: Double, h: Double)
    case dot
}

func describe(_ s: Shape) -> String {
    switch s {
    case .circle(radius: let r) where r > 5.0: return "big circle"
    case .circle(var r):
        r *= 2.0
        return "circle of diameter \(r)"
    case let .rect(w, h): return "rect \(w)x\(h)"
    case Shape.dot: return "dot"
    }
}
print(describe(.circle(radius: 1.0)), describe(.rect(w: 2.0, h: 3.0)), describe(.dot))
```

```output
circle of diameter 2.0 rect 2.0x3.0 dot
```

A case name that exists in more than one enum must be qualified (`Shape.dot`) when the type of the
value being matched is not known.

## Optional patterns

`x?` matches a non-`nil` optional and binds its value; `nil` (or `.none`) matches `nil`;
`.some(p)` matches a value.

```swift
let values: [Int?] = [4, nil, 12]
for v in values {
    switch v {
    case let x? where x > 10: print("big", x)
    case .some(let x): print("some", x)
    case nil: print("nothing")
    }
}
```

```output
some 4
nothing
big 12
```

## Expression patterns: literals and ranges

A literal matches an equal value, and a range matches the values it contains. String and character
literals compare by canonical equivalence (as Swift's `~=` does), so `"caf\u{E9}"` matches
`"cafe\u{301}"`.

```swift
func kind(_ c: Character) -> String {
    switch c {
    case "a", "e", "i", "o", "u": return "vowel"
    case "0"..."9": return "digit"
    default: return "other"
    }
}

func size(_ n: Int) -> String {
    switch n {
    case ..<0: return "negative"
    case 0: return "zero"
    case 1..<10: return "small"
    case 10...: return "large"
    default: return "unreachable"
    }
}

let word = "caf\u{E9}"
switch word {
case "cafe\u{301}": print("canonically equal")
default: print("different")
}
print(kind("e"), kind("7"), kind("x"), size(-1), size(0), size(5), size(50))
```

```output
canonically equal
vowel digit other negative zero small large
```

A range bound can also be a constant path such as `Int.min`:

```swift
let n = -3
switch n {
case Int.min..<0: print("negative")
default: print("not negative")
}
```

```output
negative
```

## Type-casting patterns

`is T` matches a value of type `T`, and `let x as T` binds it as a `T`, as the `is` and `as?`
operators test (see [Expressions](expressions.md#casts)). They work wherever a pattern matches
(`switch`, `if case`, `guard case`, `while case`, `for case`, `catch`), as the whole pattern or
inside a tuple, an optional or an enum payload, and a `where` clause can use the names they bind.

```swift
let pairs: [(Any, Int)] = [(1, 2), ("a", 3), (2.5, 1)]
for p in pairs {
    switch p {
    case (is Int, 2): print("an Int, and 2")
    case (let s as String, let n) where n > 2: print("a String", s, n)
    default: print("something else")
    }
}
let maybe: Any? = "x"
if case .some(let s as String) = maybe { print("a String", s) }
for case (let d as Double, _) in pairs { print("a Double", d) }
```

```output
an Int, and 2
a String a 3
something else
a String x
a Double 2.5
```

## `where` clauses

A `where` clause after a pattern adds a condition (a Rust match guard). It can use the names the
pattern binds.

## Patterns in other places

```swift
let pairs = [(1, "one"), (2, "two")]
for (n, name) in pairs {
    print(n, name)
}

let reply: Int? = 7
if case let x? = reply, x > 5 {
    print("got", x)
}

func check(_ s: String) -> Bool {
    guard case "ok" = s else { return false }
    return true
}
print(check("ok"), check("no"))

let tokens = ["a", "+", "b", "+"]
var plus = 0
for case "+" in tokens { plus += 1 }
print(plus)
```

```output
1 one
2 two
got 7
true false
2
```

## Binding modes

A pattern over an owned value moves the bound payloads out of it; a pattern over a borrow (`switch
borrow x`, `switch self` in a method, `for x in borrow xs`) binds borrows. A `Copyable` binding is
always a plain value. See [Values and ownership](ownership.md#pattern-bindings-borrow-or-move).

## Not supported

- Expression patterns with non-literal values (`case someVariable:`); use `where`.

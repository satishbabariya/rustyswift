# Lexical structure

RustySwift source is UTF-8 text in a file with the extension `.swift`. The lexical rules are Swift's,
with the small differences listed at the end of this chapter.

## Comments

`//` starts a line comment. `/* … */` is a block comment, and block comments nest, as in Swift.
`///` doc comments are accepted and ignored.

```swift
// a line comment
/* a block comment /* with a nested one */ still a comment */
/// a doc comment
let answer = 42 // trailing comment
print(answer)
```

```output
42
```

## Statements and semicolons

A newline ends a statement. Semicolons are optional and only needed to put two statements on one
line.

```swift
let a = 1; let b = 2
print(a + b)
```

```output
3
```

## Identifiers

Identifiers follow Swift's rules: letters (including non-ASCII letters), digits (not first) and
`_`. A keyword can be used as an identifier when written between backticks.

```swift
let π = 3.14159
let `default` = "a keyword as a name"
let café = 1
print(π, `default`, café)
```

```output
3.14159 a keyword as a name 1
```

Names keep their spelling in the compiled program (rustc's naming lints are switched off), so
`camelCase` functions and `lowerCamelCase` enum cases are fine.

## Keywords

Reserved keywords: `as` `break` `case` `catch` `class` `continue` `default` `defer` `deinit` `do`
`else` `enum` `extension` `fallthrough` `false` `fileprivate` `for` `func` `guard` `if` `import`
`in` `init` `inout` `internal` `is` `let` `nil` `operator` `private` `protocol` `public` `repeat`
`rethrows` `return` `self` `Self` `static` `struct` `subscript` `super` `switch` `throw` `throws`
`true` `try` `typealias` `var` `where` `while`.

Contextual keywords, which are only special in one position: `mutating`, `nonmutating`,
`consuming`, `borrowing`, `indirect`, `prefix`, `infix`, `postfix`, `some`, `any`, `get`, `set`,
`willSet`, `didSet`, `associatedtype`, and, at the start of an expression, `copy`, `consume` and
`borrow` (see [Values and ownership](ownership.md)).

## Integer literals

Decimal, hexadecimal (`0x`), octal (`0o`) and binary (`0b`) literals, with `_` as a separator:

```swift
print(1_000_000, 0xff, 0o17, 0b1010)
```

```output
1000000 255 15 10
```

An integer literal has type `Int` (64 bits) unless the context gives it another numeric type. See
[Numerics](numerics.md).

## Floating-point literals

A floating-point literal has a fraction, an exponent, or both: `1.5`, `2.0`, `1e10`, `1.5e-3`. Its
type is `Double` unless the context says `Float`. Hexadecimal floating-point literals (`0x1p4`)
are not supported.

```swift
print(1.5, 1e10, 1.5e-3)
```

```output
1.5 10000000000.0 0.0015
```

## String literals

A string literal is written between double quotes. Escapes are `\0`, `\\`, `\t`, `\n`, `\r`,
`\"`, `\'` and `\u{n}` (a Unicode scalar, 1 to 8 hex digits). `\(expr)` interpolates an
expression.

```swift
let n = 3
print("tab:\t| quote:\" backslash:\\ smile:\u{1F600} n+1=\(n + 1)")
```

```output
tab:	| quote:" backslash:\ smile:😀 n+1=4
```

**Multi-line strings** start with `"""` at the end of a line and end with `"""` on a line of its
own. The indentation of the closing delimiter is removed from every line, and a `\` at the end of
a line joins it with the next one:

```swift
let report = """
    Report:
      total = \(2 + 2) \
    (checked)
    done
    """
print(report)
```

```output
Report:
  total = 4 (checked)
done
```

**Raw strings** are delimited by `#"` and `"#`. Backslashes are literal, and interpolation is
written `\#(expr)`:

```swift
let total = 7
print(#"a raw \n string with "quotes" and \#(total)"#)
```

```output
a raw \n string with "quotes" and 7
```

## Character literals

A double-quoted literal is a `Character` where the context expects one. RustySwift also accepts
single-quoted character literals, `'x'`, which Swift does not have:

```swift
let c: Character = "é"
let d: Character = 'x'
print(c, d)
```

```output
é x
```

## Operators and whitespace

As in Swift, whitespace decides how an operator is used: an operator with whitespace on both sides
(or on neither) is binary, one attached to the following operand is prefix, and one attached to
the preceding operand is postfix. Whitespace on only one side of a binary operator is an error:

```swift,fail
let a = 1
let b = a+ 2
```

```error
`+` is used as a binary operator but has whitespace on one side only
```

The operators are Swift's standard ones:

| kind | operators |
|---|---|
| prefix | `-` `!` `~` `&` (only for an `inout` argument) |
| postfix | `!` (force-unwrap) |
| multiplicative | `*` `/` `%` `&` |
| additive | `+` `-` `|` `^` |
| shift | `<<` `>>` |
| range | `..<` `...` |
| cast | `as`, `is`, `as?`, `as!` (the last three only on class references, errors and `any P` values) |
| nil-coalescing | `??` |
| comparison | `==` `!=` `<` `<=` `>` `>=` |
| logical | `&&` `||` |
| ternary | `? :` |
| assignment | `=` `+=` `-=` `*=` `/=` `%=` `&=` `|=` `^=` `<<=` `>>=` |

The overflow operators `&+`, `&-` and `&*` are not supported yet ([issue #50](https://github.com/satishbabariya/rustyswift/issues/50)).

### Custom operators

As in Swift, a run of operator characters that is not a standard operator is one custom
operator: `<>`, `|>`, `**`, or one spelled with Unicode operator characters (`•`, `√`, `⊕`).
Declare it, and give it functions:

```swift
precedencegroup ExponentPrecedence { higherThan: MultiplicationPrecedence associativity: right }
infix operator **: ExponentPrecedence
infix operator <>: AdditionPrecedence
prefix operator √

func ** (base: Int, exp: Int) -> Int { exp == 0 ? 1 : base * (base ** (exp - 1)) }
prefix func √ (x: Double) -> Double { x.squareRoot() }

protocol Monoid { static var empty: Self { get }; static func <> (a: Self, b: Self) -> Self }
extension String: Monoid {
    static var empty: String { "" }
    static func <> (a: String, b: String) -> String { a + b }
}
func concatAll<M: Monoid>(_ xs: [M]) -> M { xs.reduce(M.empty, <>) }

print(2 ** 3 ** 2, √16.0, "a" <> "b", concatAll(["x", "y"]))
```

```output
512 4.0 ab xy
```

- An operator function is a free function or a `static func` of an operand's type (also a
  protocol requirement, so `M: Monoid` finds `<>`). Its parameters have no argument labels.
- An infix operator without a group has Swift's `DefaultPrecedence`. A `precedencegroup` sits
  between the groups it is `higherThan` and `lowerThan`.
- `prefix func` and `postfix func` declare the prefix and postfix forms. An operator whose first
  parameter is `inout` (`func <>= (lhs: inout T, rhs: T)`) takes its left operand in place.
- Declarations reach every file of the module, and a library's reach its clients.
- An operator that no function implements is an error:

```swift,fail
print(1 <-> 2)
```

```error
no operator function `<->` is declared
```

## Attributes

An attribute starts with `@`. RustySwift understands:

- `@derive(...)`, which passes Rust derives through, for example `@derive(Debug, Clone)`;
- `@escaping` on a parameter type, for a closure that the function may store or return (see
  [Closures](closures.md)); `@Sendable` on a function type, for a closure that may be sent to
  another task (see [Sendable](concurrency.md#sendable)).
- `@Name` before a parameter's name (`func div(@HTMLBuilder _ content: () -> [Node])`) or on a
  function or computed property applies a result builder; it can have generic arguments
  (`@ArrayBuilder<Int>`). See [Result builders](declarations.md#result-builders).

## Differences from Swift

- Single-quoted character literals (`'x'`) are a RustySwift addition.
- Hexadecimal floating-point literals and the overflow operators (`&+`) are not supported.
- `#available` and `#selector`/`#keyPath`-style expressions do not exist. `#if` / `#elseif` /
  `#else` / `#endif` are Swift's ([Conditional compilation](statements.md#conditional-compilation-if)).
  `#name(…)` calls a Rust macro ([Rust macros](rust-interop.md#rust-macros)); `#line`,
  `#column`, `#file`, `#fileID`, `#filePath`, `#function`, `#warning` and `#error` are Swift's.

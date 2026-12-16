# Deferred initialization through do/catch; generic error types (#255, #260)

**#255.** A `do` whose body completes now leaves the whole `do`/`catch` at once,
`break 'done`, instead of yielding `Ok(())` to the error match. The inner labeled block
then only produces errors. When every catch clause leaves the scope (`return`,
`fatalError`, `throw`), the match after it diverges, and rustc sees that a deferred `let`
assigned in the body is initialized after the `do`:

```swift
let x: [Int]
do { x = try load() } catch { return }
print(x)
```

The outer label is the user's label if the `do` has one, else a fresh one. A `break` to
the user's label from inside the body still leaves the same block.

**#260.** For a generic error type:

- the `Display` impl carries `where Self: SwiftDescription + Debug`;
- the `std::error::Error` impl carries `where Self: Debug + Display`.

So `enum E<T>: Error` is an error for every printable `T`, which is every tswift type.
Swift instead requires `Sendable`.

`catch E.case` builds its matcher as `Catch::<_, E<_, …>>`, with one inferred argument
per generic parameter. The index records the generic parameters of each enum in
`Index::enum_generics`. With typed throws, the arguments come from the thrown type.
With untyped `throws`, they must come from the patterns. A clause that leaves them
unknown is a rustc inference error.

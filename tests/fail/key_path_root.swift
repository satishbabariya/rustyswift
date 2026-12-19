// error: cannot convert key path root type 'Inner' to contextual type 'Outer'
// error: key path of type 'KeyPath<String, Int>' cannot be applied to a base of type 'Outer'
// error: cannot infer key path type from context; consider explicitly specifying a root type
// error: value of type 'Outer' has no member 'missing'
// error: `PartialKeyPath` is not supported in rustyswift
// error: `AnyKeyPath` is not supported in rustyswift
struct Inner { var v: Int }
struct Outer { var inner: Inner }
let o = Outer(inner: Inner(v: 1))
print(o[keyPath: \Inner.v])
let count = \String.count
print(o[keyPath: count])
let unrooted = \.inner
let missing = \Outer.missing
let partial: PartialKeyPath<Outer> = \Outer.inner
let any: AnyKeyPath = \Outer.inner

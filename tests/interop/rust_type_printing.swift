// Printing crate types (#427, gap 5): `print`, interpolation and `String(describing:)` use a
// type's `Display` when it has one (Swift's `CustomStringConvertible`), else its `Debug`;
// `debugPrint` prefers `Debug` (Swift's `CustomDebugStringConvertible`). An Optional, a Result or
// a dictionary of crate values prints in Swift's format with each value's `Debug` form.
import serde_json.from_str
import serde_json.Value

let v: Value = from_str("{\"a\": [1, 2], \"b\": null}").unwrap()
print(v)
print("value: \(v)")
print(String(describing: v))
debugPrint(v)
let a: Value = v.get("a").cloned().unwrap()
print(a)
let n: serde_json.Number = from_str("2.5").unwrap()
print(n, [n])

let found: Value? = v.get("b").cloned()
print(found)
let missing: Value? = v.get("c").cloned()
print(missing)

let bad: Result<Value, serde_json.Error> = from_str("{")
print(bad)
switch bad {
case .success: print("parsed")
case .failure(let e):
    print("error:", e)
    debugPrint(e)
}
let ok: Result<Value, serde_json.Error> = from_str("[true]")
print(ok)

var byName: [String: Value] = [:]
byName["x"] = a
print(byName)
let none: [String: Value] = [:]
print(none)

// `import serde_json` imports every public name (from_str, to_value, Value, …); `import Foundation`
// is not a crate and is still ignored.
import serde
import serde_json
import Foundation

@derive(Serialize, Deserialize)
struct P {
    var name: String
    var n: Int
}

func load(_ s: String) -> Result<P, serde_json.Error> {
    from_str(borrow s)
}

let v: Value = to_value(borrow P(name: "a", n: 3)).unwrap()
print(v)
print(to_string(borrow v).unwrap())
switch load("{\"name\": \"b\", \"n\": 4}") {
case .success(let p): print(p.name, p.n)
case .failure(let e): print(e)
}

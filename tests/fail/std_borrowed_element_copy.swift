// error: the value is borrowed: copy it
// error: out.append(copy k)
// not-error: SwiftArray
// not-error: isn't in scope
// not-error: declare it with `var`
import std.collections.BTreeMap

var m = BTreeMap<String, Int>()
m.insert("a", 1)
var out: [String] = []
for k in m.keys().rev() {
    out.append(k)
}
print(out)

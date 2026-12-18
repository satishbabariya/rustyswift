import std.collections

// Names declared in other files of the module beat the runtime's (`max`) and an
// imported module's (`HashMap`), and are found inside string interpolations too.
let c = Token(name: "zed")
print(c.name, max(2, 7))
var m = HashMap()
m.put("k")
print("size \(m.size) \(Limits.top)")
print(describeAll())

// error: `HashMap`
// not-error: `Dictionary`
// A missing type is named as written, not as the core type it stands for (#427).
var counts = HashMap<String, Int>()
counts.insert("a", 1)
print(counts.len())

// Object identity: ObjectIdentifier in a Set and as a dictionary key, `===` on optionals.
final class Tag {
    let label: String

    init(_ label: String) {
        self.label = label
    }
}

let a = Tag("a")
let b = Tag("a")
let refs = [copy a, copy b, copy a, Tag("c"), copy b]
var seen = Set<ObjectIdentifier>()
var unique: [Tag] = []
for i in 0..<refs.count {
    let t = refs[i]
    if seen.insert(ObjectIdentifier(t)).inserted {
        unique.append(t)
    }
}
print(unique.count, unique.map { $0.label })
print(a === b, a.label == b.label, unique[0] === a, unique[1] === b)

var counts: [ObjectIdentifier: Int] = [:]
for i in 0..<refs.count {
    counts[ObjectIdentifier(refs[i]), default: 0] += 1
}
print(counts[ObjectIdentifier(a)]!, counts[ObjectIdentifier(b)]!, counts.count)

let maybe: Tag? = copy a
let none: Tag? = nil
print(maybe === a, maybe !== b, none === nil, none === a)
print(refs.firstIndex(where: { $0 === b })!, refs.lastIndex(where: { $0 === a })!)
print(unique.contains { $0 === b }, refs.filter { $0 === a }.count)

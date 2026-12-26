enum Mode { case on, off }
struct State { var mode: Mode; var tags: [Int] }
@dynamicMemberLookup
struct Box<T> {
    var value: T
    subscript<U>(dynamicMember kp: WritableKeyPath<T, U>) -> U {
        get { value[keyPath: kp] }
        set { value[keyPath: kp] = newValue }
    }
}
@dynamicMemberLookup
struct Bag {
    var storage: [String: [Int]] = [:]
    subscript(dynamicMember key: String) -> [Int] {
        get { storage[key] ?? [] }
        set { storage[key] = newValue }
    }
}
var b = Box(value: State(mode: .on, tags: [1]))
let m = b.mode
print(m == .on)
switch b.mode { case .on: print("on"); case .off: print("off") }
b.tags.append(2)
print(b.tags, b.value.tags)
var bag = Bag()
bag.items.append(2)
bag.items.append(3)
print(bag.items, bag.storage)
struct Rows {
    var data: [[Int]] = [[], []]
    subscript(i: Int) -> [Int] { get { data[i] } set { data[i] = newValue } }
}
var r = Rows()
r[0].append(5)
r[1] += [7]
r[1][0] += 1
print(r.data)
var b2 = Box(value: State(mode: .on, tags: [1]))
let m2 = b2.mode
print(m2 == .on)
switch b2.mode { case .on: print("on"); case .off: print("off") }
b2[dynamicMember: \State.tags].append(2)
print(b2.tags, b.value.tags)
var bag2 = Bag()
bag2[dynamicMember: "items"].append(2)
bag2[dynamicMember: "items"].append(3)
print(bag2.items, bag.storage)

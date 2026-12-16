// Bit flags with OptionSet: static members, set algebra (union, intersection, subtracting),
// contains/insert/remove, and raw values.
struct Permissions: OptionSet {
    let rawValue: Int

    static let read = Permissions(rawValue: 1 << 0)
    static let write = Permissions(rawValue: 1 << 1)
    static let execute = Permissions(rawValue: 1 << 2)
    static let admin = Permissions(rawValue: 1 << 3)

    static let readWrite: Permissions = [.read, .write]
    static let all: Permissions = [.read, .write, .execute, .admin]
}

func describe(_ p: Permissions) -> String {
    var names: [String] = []
    if p.contains(.read) { names.append("r") }
    if p.contains(.write) { names.append("w") }
    if p.contains(.execute) { names.append("x") }
    if p.contains(.admin) { names.append("A") }
    return names.isEmpty ? "-" : names.joined()
}

var user: Permissions = [.read]
print(describe(user), user.rawValue)
user.insert(.write)
print(describe(user), user == .readWrite)
user.formUnion([.execute])
print(describe(user), user.rawValue)
user.remove(.write)
print(describe(user), user.contains(.write))
let shared = user.intersection(.readWrite)
print(describe(shared), describe(Permissions.all.subtracting(user)))
print(describe(Permissions(rawValue: 10)), describe([]), Permissions.all.rawValue)
print(user.isSubset(of: .all), Permissions.readWrite.isSuperset(of: .read), user.isDisjoint(with: .admin))
let roles: [(String, Permissions)] = [("guest", [.read]), ("dev", [.read, .write, .execute]), ("root", .all)]
for (name, perms) in roles where perms.contains(.execute) {
    print(name, describe(perms))
}

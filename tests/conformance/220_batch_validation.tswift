// Validating a batch of records concurrently with a throwing task group. A record that fails
// validation throws; the group rethrows the first error and cancels the remaining children.
// Only one record per batch is invalid, so the error does not depend on completion order.
struct Record {
    let id: Int
    let email: String
    let age: Int
}

enum ValidationError: Error, CustomStringConvertible {
    case badEmail(id: Int, String)
    case badAge(id: Int, Int)

    var description: String {
        switch self {
        case .badEmail(let id, let email): return "record \(id): bad email '\(email)'"
        case .badAge(let id, let age): return "record \(id): bad age \(age)"
        }
    }
}

func validate(_ r: Record) async throws -> Int {
    await Task.yield()
    let parts = r.email.split(separator: "@")
    guard parts.count == 2, parts[1].contains(".") else {
        throw ValidationError.badEmail(id: r.id, r.email)
    }
    guard (0...150).contains(r.age) else {
        throw ValidationError.badAge(id: r.id, r.age)
    }
    return r.id
}

func validateAll(_ records: [Record]) async throws -> [Int] {
    try await withThrowingTaskGroup(of: Int.self) { group in
        for r in records {
            group.addTask { try await validate(r) }
        }
        var ok: [Int] = []
        for try await id in group {
            ok.append(id)
        }
        return ok.sorted()
    }
}

func batch(_ start: Int, _ emails: [String], _ ages: [Int]) -> [Record] {
    var out: [Record] = []
    for i in 0..<emails.count {
        out.append(Record(id: start + i, email: emails[i], age: ages[i]))
    }
    return out
}

let batches = [
    batch(1, ["a@x.io", "b@y.org", "c@z.com"], [30, 41, 25]),
    batch(10, ["d@x.io", "broken", "f@z.com"], [19, 22, 64]),
    batch(20, ["g@x.io", "h@y.org"], [33, 200]),
    batch(30, [], []),
]

var accepted = 0
for b in batches {
    do {
        let ids = try await validateAll(b)
        accepted += ids.count
        print("valid:", ids)
    } catch let e as ValidationError {
        print("rejected batch:", e)
    } catch {
        print("unexpected:", error)
    }
}
print("accepted records:", accepted)

// `waitForAll` rethrows as well
do {
    try await withThrowingTaskGroup(of: Void.self) { group in
        group.addTask { _ = try await validate(Record(id: 99, email: "q@q.q", age: -1)) }
        try await group.waitForAll()
    }
} catch {
    print("waitForAll:", error)
}

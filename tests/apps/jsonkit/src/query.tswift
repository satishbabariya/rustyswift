/// One step of a path: `.name` or `[index]`.
public enum Step: Equatable, CustomStringConvertible {
    case key(String)
    case index(Int)

    public var description: String {
        switch self {
        case .key(let k): return "." + k
        case .index(let i): return "[\(i)]"
        }
    }
}

public enum PathError: Error, Equatable {
    case syntax(String)
    case missing(String)
}

/// Splits `servers[0].name` into steps.
public func steps(_ path: String) throws(PathError) -> [Step] {
    var out: [Step] = []
    var name = ""
    var number = ""
    var inIndex = false
    for c in borrow path {
        if inIndex {
            if c == "]" {
                guard let i = Int(number) else { throw PathError.syntax(copy path) }
                out.append(.index(i))
                number = ""
                inIndex = false
            } else {
                number.append(c)
            }
        } else if c == "." || c == "[" {
            if !name.isEmpty {
                out.append(.key(name))
                name = ""
            }
            inIndex = c == "["
        } else {
            name.append(c)
        }
    }
    if inIndex { throw PathError.syntax(copy path) }
    if !name.isEmpty { out.append(.key(name)) }
    return out
}

/// The value at `path`, or a `missing` error naming the first step that failed.
public func lookup(_ root: borrowing JSON, _ path: String) throws(PathError) -> JSON {
    var current = copy root
    var walked = ""
    for step in try steps(path) {
        walked += step.description
        let next: JSON?
        switch step {
        case .key(let k): next = current.member(k)
        case .index(let i): next = current.element(i)
        }
        guard let n = next else { throw PathError.missing(walked) }
        current = n
    }
    return current
}

/// Every path to a scalar, in document order.
public func leafPaths(_ root: borrowing JSON) -> [String] {
    var out: [String] = []
    collect(root, "", &out)
    return out
}

private func collect(_ value: borrowing JSON, _ prefix: String, _ out: inout [String]) {
    switch value {
    case .array(let items):
        for (i, item) in items.enumerated() {
            collect(item, prefix + "[\(i)]", &out)
        }
    case .object(let members):
        for m in members {
            collect(m.value, prefix.isEmpty ? copy m.key : prefix + "." + m.key, &out)
        }
    default:
        out.append(copy prefix)
    }
}

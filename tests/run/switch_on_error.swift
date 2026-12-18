// `switch` over an `Error` value matches cases of concrete error types, like `catch` clauses.
enum NetError: Error {
    case timeout(seconds: Int)
    case refused
}

enum ParseError: Error {
    case badToken(String)
}

func describe(_ e: Error) -> String {
    switch e {
    case NetError.timeout(let s) where s > 10: return "long timeout \(s)s"
    case NetError.timeout(let s): return "timeout \(s)s"
    case NetError.refused: return "refused"
    case let ParseError.badToken(t): return "bad token \(t)"
    default: return "other"
    }
}

struct Other: Error {}

func check(_ e: Error) {
    switch e {
    case NetError.refused:
        print("retry")
    default:
        print("give up")
    }
}

let errors: [Error] = [NetError.timeout(seconds: 30), NetError.timeout(seconds: 2), NetError.refused, ParseError.badToken("}"), Other()]
for e in errors {
    print(describe(e))
}
check(NetError.refused)
check(Other())

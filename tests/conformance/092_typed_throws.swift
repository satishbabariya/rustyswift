// Ownership: `validate` loops over the password and then reads it again, so it loops over `copy pw` (valid Swift 5.9+).
// Typed throws (Swift 6): `throws(E)` functions, a typed `do` whose catch sees `E`,
// a typed error carried through a generic helper, and conversion between error types.
enum ValidationError: Error {
    case tooShort(min: Int)
    case missingDigit
    case forbidden(Character)
}

enum SignupError: Error {
    case invalidPassword(ValidationError)
    case nameTaken(String)
}

func validate(_ pw: String) throws(ValidationError) {
    if pw.count < 6 {
        throw .tooShort(min: 6)
    }
    for c in copy pw where c == " " || c == "%" {
        throw .forbidden(c)
    }
    if !pw.contains(where: { $0.isNumber }) {
        throw .missingDigit
    }
}

func message(for e: ValidationError) -> String {
    switch e {
    case .tooShort(let min): return "at least \(min) characters"
    case .missingDigit: return "needs a digit"
    case .forbidden(let c): return "may not contain '\(c)'"
    }
}

func signup(_ name: String, _ pw: String, taken: [String]) throws(SignupError) -> String {
    if taken.contains(name) {
        throw .nameTaken(name)
    }
    do {
        try validate(pw)
    } catch {
        throw .invalidPassword(error)
    }
    return "welcome \(name)"
}

func attempt<T>(_ body: () throws(SignupError) -> T) -> T? {
    do {
        return try body()
    } catch {
        // Swift needs a catch-all clause even when the patterns cover every case of `E`
        switch error {
        case .nameTaken(let n):
            print("  \(n) is taken")
        case .invalidPassword(let v):
            print("  bad password: \(message(for: v))")
        }
    }
    return nil
}

let taken = ["root", "admin"]
let tries = [("ann", "pa55word"), ("root", "secret1"), ("bob", "abc"), ("cy", "pass word1"), ("dee", "password")]
for (name, pw) in tries {
    print("\(name):")
    if let msg = attempt({ () throws(SignupError) -> String in try signup(copy name, copy pw, taken: copy taken) }) {
        print("  \(msg)")
    }
}

do {
    try validate("50%off!")
} catch {
    print(message(for: error))
}

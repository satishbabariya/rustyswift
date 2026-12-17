// String utilities without Foundation: trimming, slugs, replacing, prefix/suffix tests,
// parsing an INI-like config into sorted output.
func trim(_ s: String) -> String {
    var chars = Array(s)
    while let f = chars.first, f.isWhitespace {
        chars.removeFirst()
    }
    while let l = chars.last, l.isWhitespace {
        chars.removeLast()
    }
    return String(chars)
}

func slug(_ s: String) -> String {
    var out = ""
    var lastDash = true
    for ch in s.lowercased() {
        if ch.isLetter && ch.isASCII || ch.isNumber && ch.isASCII {
            out.append(ch)
            lastDash = false
        } else if !lastDash {
            out.append("-")
            lastDash = true
        }
    }
    if out.hasSuffix("-") {
        out.removeLast()
    }
    return out
}

print("[" + trim("  \t hello world \n ") + "]", "[" + trim("   ") + "]")
print(slug("Hello, World! 2024 edition"), slug("  --Swift & Rust--  "), slug("Crème brûlée"))
print("a-b-c".replacing("-", with: "+"), "banana".replacing("an", with: "AN"))
print("main.swift".hasSuffix(".swift"), "main.swift".hasPrefix("Main"), [1, 2, 3].starts(with: [1, 2]))

let config = """
# settings
[server]
host = example.org
port = 8080

[client]
retries=3
  name =  rustyswift test
"""
var section = ""
var entries: [String: String] = [:]
for raw in config.split(separator: "\n") {
    let line = trim(String(raw))
    if line.isEmpty || line.hasPrefix("#") {
        continue
    }
    if line.hasPrefix("[") && line.hasSuffix("]") {
        section = String(line.dropFirst().dropLast())
        continue
    }
    if let eq = line.firstIndex(of: "=") {
        let key = trim(String(line[..<eq]))
        let value = trim(String(line[line.index(after: eq)...]))
        entries[section + "." + key] = value
    }
}
for key in entries.keys.sorted() {
    print(key, "=", entries[key]!)
}
let port = Int(entries["server.port"] ?? "") ?? 0
print(port + 1, Int(entries["client.retries"]!)! * 2, entries["client.missing"] == nil)

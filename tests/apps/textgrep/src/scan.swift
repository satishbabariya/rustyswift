import std.fs.File
import std.io
import std.io.BufRead

/// wc-style totals of one input.
struct Counts {
    var lines = 0
    var words = 0
    var bytes = 0
    var matches = 0

    static func + (a: Counts, b: Counts) -> Counts {
        Counts(lines: a.lines + b.lines, words: a.words + b.words, bytes: a.bytes + b.bytes, matches: a.matches + b.matches)
    }
}

struct Match {
    let line: Int
    let text: String
}

struct Scanner {
    let options: Options

    func matches(_ line: String) -> Bool {
        let hay = options.ignoreCase ? line.lowercased() : line
        return hay.contains(options.pattern) != options.invert
    }

    /// Scans lines from any buffered reader.
    func scan<R: BufRead>(_ reader: R) throws -> (Counts, [Match]) {
        var c = Counts()
        var found: [Match] = []
        for (i, line) in reader.lines().enumerated() {
            let text = try line
            c.lines += 1
            c.bytes += text.utf8.count + 1
            c.words += Int(text.split_whitespace().count())
            if matches(text) {
                c.matches += 1
                found.append(Match(line: i + 1, text: text))
            }
        }
        return (c, found)
    }

    func scanFile(_ path: String) throws -> (Counts, [Match]) {
        let file = try File.open(path)
        return try scan(io.BufReader.new(file))
    }

    func scanStdin() throws -> (Counts, [Match]) {
        let stdin = io.stdin()
        return try scan(stdin.lock())
    }
}

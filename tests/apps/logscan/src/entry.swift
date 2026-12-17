import std.io
import std.fs.File
import std.path.Path

enum Level: Int, Comparable, CaseIterable {
    case debug = 0
    case info
    case warn
    case error
    case fatal

    init?(word: String) {
        switch word {
        case "DEBUG": self = .debug
        case "INFO": self = .info
        case "WARN": self = .warn
        case "ERROR": self = .error
        case "FATAL": self = .fatal
        default: return nil
        }
    }

    var name: String {
        switch self {
        case .debug: return "debug"
        case .info: return "info"
        case .warn: return "warn"
        case .error: return "error"
        case .fatal: return "fatal"
        }
    }

    static func < (a: Level, b: Level) -> Bool { a.rawValue < b.rawValue }
}

struct Entry {
    var time: String
    var level: Level
    var component: String
    var message: String
}

/// One line of a `.log` file: `<time> <LEVEL> <component> <message…>`.
func parseEntry(_ line: String, file: String, number: Int) throws(AppError) -> Entry {
    let words = line.split_whitespace().map { String($0) }
    guard words.count >= 4 else {
        throw AppError.parse(file: file, line: number, reason: "expected `<time> <LEVEL> <component> <message>`")
    }
    guard let level = Level(word: words[1]) else {
        throw AppError.parse(file: file, line: number, reason: "unknown level `\(words[1])`")
    }
    // the message keeps its own spacing: everything after the component
    let afterComponent = line.find(borrow words[2])! + words[2].len()
    let message = line[bytes: afterComponent...].trim().to_string()
    return Entry(time: words[0], level: level, component: words[2], message: message)
}

struct LogFile {
    var path: String
    var entries: [Entry] = []
    var skipped = 0
    var problems: [AppError] = []
}

/// Reads a log line by line with `BufRead.lines()`. A malformed line is recorded and skipped;
/// an I/O error ends the file.
func readLog(_ path: borrowing Path) throws(AppError) -> LogFile {
    let name = path.display().to_string()
    let file = try File.open(path)
    var log = LogFile(path: name)
    var number = 0
    for line in BufReader.new(file).lines() {
        let text = try line
        number += 1
        if text.trim().isEmpty || text.starts_with("#") {
            log.skipped += 1
            continue
        }
        do {
            log.entries.append(try parseEntry(text, file: name, number: number))
        } catch {
            log.problems.append(error)
        }
    }
    return log
}

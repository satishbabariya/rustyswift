import std.io
import std.process

let options: Options
do {
    options = try Options.fromEnvironment()
} catch {
    print(error)
    process.exit(2)
}

let scanner = Scanner(options: options)
var total = Counts()
var failed: [String] = []
for input in options.inputs {
    let name = input == "-" ? "(stdin)" : input
    do {
        let (counts, found) = input == "-" ? try scanner.scanStdin() : try scanner.scanFile(input)
        total = total + counts
        for m in found {
            print(options.lineNumbers ? "\(name):\(m.line): \(m.text)" : "\(name): \(m.text)")
        }
        if options.counts {
            print("\(counts.lines, format: ">4") \(counts.words, format: ">4") \(counts.bytes, format: ">5") \(counts.matches, format: ">3") \(name)")
        }
    } catch let e as io.Error {
        failed.append("\(name): \(e.kind())")
    } catch {
        failed.append("\(name): \(error)")
    }
}
print("\(total.lines, format: ">4") \(total.words, format: ">4") \(total.bytes, format: ">5") \(total.matches, format: ">3") total")
for f in failed {
    print("error:", f)
}

// the flags parsed from other command lines
for line in [["-x", "a"], [], ["-vn", "a", "data/greek.txt"]] {
    do {
        let o = try Options.parse(line)
        print("parsed: pattern=\(o.pattern) invert=\(o.invert) numbers=\(o.lineNumbers) inputs=\(o.inputs)")
        if o.invert {
            let (c, found) = try Scanner(options: o).scanFile(o.inputs[0])
            print("  \(c.matches) of \(c.lines) lines lack '\(o.pattern)': \(found.map { $0.line })")
        }
    } catch {
        print("rejected:", error)
    }
}

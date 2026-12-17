// An `@main` type with an async `main`: a small report job that loads monthly figures
// concurrently, aggregates them, and prints a table. The work is in static methods and a
// struct, the entry point awaits it.
struct Month {
    let name: String
    let sales: [Int]

    var total: Int { sales.reduce(0, +) }
}

enum Store {
    static func load(_ index: Int) async -> Month {
        let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
        var sales: [Int] = []
        for day in 0..<(3 + index % 3) {
            sales.append((index + 1) * 10 + day)
        }
        for _ in 0..<(6 - index) {
            await Task.yield()
        }
        return Month(name: names[index], sales: sales)
    }
}

struct Report {
    let months: [Month]

    func render() -> [String] {
        let best = months.max { $0.total < $1.total }!
        var lines = months.map { m in
            let bar = String(repeating: "#", count: m.total / 20)
            let mark = m.name == best.name ? " <- best" : ""
            return "\(m.name) \(String(m.total).padded(4)) \(bar)\(mark)"
        }
        lines.append("total \(months.reduce(0) { $0 + $1.total })")
        return lines
    }
}

extension String {
    func padded(_ width: Int) -> String {
        String(repeating: " ", count: max(0, width - count)) + self
    }
}

@main
struct ReportJob {
    static func main() async {
        let months = await withTaskGroup(of: (Int, Month).self) { group in
            for i in 0..<6 {
                group.addTask { (i, await Store.load(i)) }
            }
            var loaded: [(Int, Month)] = []
            for await entry in group {
                loaded.append(entry)
            }
            return loaded.sorted { $0.0 < $1.0 }.map { $0.1 }
        }
        print("loaded \(months.count) months")
        for line in Report(months: months).render() {
            print(line)
        }
    }
}

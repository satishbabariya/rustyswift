// Calendar arithmetic on a value type: leap years, days in month, day of week (via days
// since a fixed epoch), adding days, differences between dates, and Comparable sorting.
struct Day: Comparable, Hashable, CustomStringConvertible {
    let year: Int
    let month: Int
    let day: Int

    static func isLeap(_ y: Int) -> Bool {
        (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
    }

    static func daysIn(_ m: Int, _ y: Int) -> Int {
        switch m {
        case 2: return isLeap(y) ? 29 : 28
        case 4, 6, 9, 11: return 30
        default: return 31
        }
    }

    // days since 2000-01-01 (a Saturday)
    var ordinal: Int {
        var n = 0
        for y in 2000..<year {
            n += Day.isLeap(y) ? 366 : 365
        }
        for m in 1..<month {
            n += Day.daysIn(m, year)
        }
        return n + day - 1
    }

    init(_ year: Int, _ month: Int, _ day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }

    init(ordinal: Int) {
        var rest = ordinal
        var y = 2000
        while rest >= (Day.isLeap(y) ? 366 : 365) {
            rest -= Day.isLeap(y) ? 366 : 365
            y += 1
        }
        var m = 1
        while rest >= Day.daysIn(m, y) {
            rest -= Day.daysIn(m, y)
            m += 1
        }
        self.init(y, m, rest + 1)
    }

    var weekday: String {
        let names = ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"]
        return names[ordinal % 7]
    }

    func adding(days: Int) -> Day { Day(ordinal: ordinal + days) }

    static func - (a: Day, b: Day) -> Int { a.ordinal - b.ordinal }

    static func < (a: Day, b: Day) -> Bool { (a.year, a.month, a.day) < (b.year, b.month, b.day) }

    var description: String {
        let mm = month < 10 ? "0\(month)" : "\(month)"
        let dd = day < 10 ? "0\(day)" : "\(day)"
        return "\(year)-\(mm)-\(dd)"
    }
}

print([1900, 2000, 2023, 2024, 2100].map { Day.isLeap($0) })
let d = Day(2024, 2, 28)
print(d, d.weekday, d.adding(days: 1), d.adding(days: 2), d.adding(days: 2).weekday)
print(Day(2000, 1, 1).weekday, Day(2024, 7, 4).weekday, Day(2031, 12, 25).weekday)
print(Day(2025, 3, 1) - Day(2024, 3, 1), Day(2024, 3, 1) - Day(2023, 3, 1))
let start = Day(2023, 12, 20)
print((0..<4).map { start.adding(days: $0 * 5).description })
let dates = [Day(2024, 5, 1), Day(2023, 11, 30), Day(2024, 1, 15), Day(2023, 11, 2)]
print(dates.sorted(), dates.max()!)
print(Set(dates + [Day(2024, 1, 15)]).count, Day(ordinal: Day(2033, 8, 9).ordinal))
let fridays13 = (0..<(365 * 2)).map { Day(2026, 1, 1).adding(days: $0) }.filter { $0.day == 13 && $0.weekday == "Fri" }
print(fridays13)

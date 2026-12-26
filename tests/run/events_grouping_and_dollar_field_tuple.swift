struct Event: Hashable { let name: String; let day: Int; let tags: Set<String> }
let events = [Event(name: "standup", day: 1, tags: ["work"]), Event(name: "gym", day: 1, tags: ["health"]),
              Event(name: "review", day: 2, tags: ["work", "code"]), Event(name: "run", day: 3, tags: ["health"])]
let byDay = Dictionary(grouping: events, by: \.day)
for day in byDay.keys.sorted() { print(day, byDay[day]!.map(\.name).sorted()) }
let tagCounts = events.flatMap(\.tags).reduce(into: [String: Int]()) { $0[$1, default: 0] += 1 }
print(tagCounts.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map { "\($0.key):\($0.value)" })
let (work, rest) = events.reduce(into: ([Event](), [Event]())) { acc, e in if e.tags.contains("work") { acc.0.append(e) } else { acc.1.append(e) } }
print(work.count, rest.map(\.name), Set(events).count, events.contains { $0.day > 2 })
let lookup = Dictionary(uniqueKeysWithValues: events.map { ($0.name, $0) })
if let e = lookup["review"], e.tags.isSuperset(of: ["code"]) { print("found", e.day) }
let firstByDay = Dictionary(events.map { ($0.day, $0.name) }, uniquingKeysWith: { a, _ in a })
print(firstByDay.sorted { $0.key < $1.key }.map(\.value), events.lazy.filter { $0.day == 1 }.map(\.name).first ?? "")
var schedule = [Int: [String]]()
for e in events { schedule[e.day, default: []].append(e.name) }
schedule[1]?.removeAll { $0 == "gym" }
print(schedule.mapValues(\.count).sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: ","))
let names = events.map(\.name)
print(names.min()!, names.max(by: { $0.count < $1.count })!, names.sorted(by: >).prefix(2), names.firstIndex(of: "gym")!, names.split(whereSeparator: { $0 == "review" }).map(Array.init))

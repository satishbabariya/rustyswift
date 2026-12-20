// A struct with an implicit `init()` whose private stored properties' defaults construct its
// private nested types (one of them through a generic struct): usable from another file.
struct Heap<E> {
    var items: [E] = []
    let less: (E, E) -> Bool
    init(by less: @escaping (E, E) -> Bool) { self.less = less }
    mutating func push(_ e: E) {
        items.append(e)
        items.sort(by: less)
    }
}

struct Queue<V> {
    private struct Entry {
        let value: V
        let rank: Int
    }
    private var heap = Heap<Entry>(by: { a, b in a.rank < b.rank })
    private var added = 0
    mutating func add(_ v: V, rank: Int) {
        heap.push(Entry(value: v, rank: rank))
        added += 1
    }
    var ordered: [V] { heap.items.map { $0.value } }
    var count: Int { added }
}

struct Inbox {
    fileprivate struct Note { let text: String }
    private var notes: [Note] = [Note(text: "welcome")]
    mutating func post(_ s: String) { notes.append(Note(text: s)) }
    var texts: [String] { notes.map { $0.text } }
}

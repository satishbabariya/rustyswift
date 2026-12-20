// An app's layers on global actors: the UI state on the main actor, the persistence layer on a
// global actor of its own, and plain nonisolated helpers in between.
@globalActor actor Database {
    static let shared = Database()
}

struct Note: CustomStringConvertible {
    let id: Int
    let text: String
    var description: String { "#\(id) \(text)" }
}

@Database final class NoteStore {
    private var notes: [Int: Note] = [:]
    private var nextID = 1
    nonisolated init() {}

    func insert(_ text: String) -> Note {
        let note = Note(id: nextID, text: text)
        notes[note.id] = note
        nextID += 1
        return note
    }

    func all() -> [Note] {
        notes.values.sorted { $0.id < $1.id }
    }
}

@Database func backupName(for count: Int) -> String {
    "backup-\(count)"
}

@MainActor final class NotesViewModel {
    var visible: [String] = []
    var status = "idle"
    let store: NoteStore

    init(store: NoteStore) { self.store = store }

    func add(_ text: String) async {
        status = "saving"
        let note = await store.insert(text)
        visible.append(note.description)
        status = "saved \(note.id)"
    }

    func reload() async {
        let notes = await store.all()
        visible = notes.map { $0.text.uppercased() }
    }

    func refresh() async -> Int {
        status = "refreshing"
        await reload()
        return visible.count
    }

    nonisolated func title(for count: Int) -> String {
        count == 1 ? "1 note" : "\(count) notes"
    }
}

func wordCount(_ s: String) -> Int {
    s.split(separator: " ").count
}

func syncInBackground(_ model: NotesViewModel) async -> String {
    let notes = await model.store.all()
    let words = notes.map { wordCount($0.text) }.reduce(0, +)
    let name = await backupName(for: notes.count)
    await MainActor.run {
        model.status = "backed up to \(name)"
    }
    return "\(words) words"
}

let model = NotesViewModel(store: NoteStore())
await model.add("buy milk")
await model.add("call the plumber today")
print(model.visible, model.status)
print(await syncInBackground(model))
print(model.status)
await model.reload()
print(model.visible, model.title(for: model.visible.count))

let refresh = Task {
    // a task started on the main actor stays there
    await model.refresh()
}
print(await refresh.value, model.status)

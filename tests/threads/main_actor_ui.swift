// A UI-like model on the main actor, updated by background work on the workers: every update
// hops to the main thread (`await model.apply(...)`, `MainActor.run`), so the model's state is
// only touched there, one job at a time.

@MainActor final class Model {
    var rows: [String] = []
    var progress = 0
    func apply(_ row: String) {
        rows.append(row)
        progress += 1
    }
}

func render(_ i: Int) async -> String {
    var h = i
    for _ in 0..<500 { h = (h &* 31 &+ 7) % 10007 }
    return "row \(i): \(h % 10)"
}

let model = Model()
await withTaskGroup(of: Void.self) { group in
    for i in 0..<120 {
        group.addTask {
            let row = await render(i)
            await model.apply(row)
        }
    }
}
let more = (120..<150).map { i in
    Task.detached {
        let row = await render(i)
        await MainActor.run { model.apply(row) }
    }
}
for t in more { await t.value }
print(model.progress, model.rows.count, Set(model.rows).count)
print(model.rows.sorted().first!, model.rows.sorted().last!)

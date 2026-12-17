// Ownership: `copy` (valid Swift 5.9+) shares the view model with the tasks that update it.
// A view model confined to the main actor, fed by background work: tasks fetch pages of items
// off the main actor and hand each result back with `MainActor.run`. The model's state is only
// touched on the main actor; the rendered output sorts what arrived.
@MainActor
final class FeedViewModel {
    var items: [String] = []
    var errors: [String] = []
    var isLoading = false

    func render() -> String {
        let shown = items.sorted().joined(separator: ", ")
        return "[\(items.count) items] \(shown)" + (errors.isEmpty ? "" : " errors: \(errors.sorted())")
    }
}

enum FeedError: Error {
    case pageMissing(Int)
}

func fetchPage(_ page: Int) async throws -> [String] {
    await Task.yield()
    if page == 3 { throw FeedError.pageMissing(page) }
    var items: [String] = []
    for i in 0..<2 {
        items.append("p\(page)-\(i)")
    }
    return items
}

func refresh(_ model: FeedViewModel, pages: [Int]) async {
    await MainActor.run {
        model.isLoading = true
        model.items = []
        model.errors = []
    }
    await withTaskGroup(of: Void.self) { group in
        for page in pages {
            let m = copy model
            group.addTask {
                do {
                    let fetched = try await fetchPage(page)
                    await MainActor.run {
                        m.items.append(contentsOf: fetched)
                    }
                } catch {
                    await MainActor.run {
                        m.errors.append("page \(page) missing")
                    }
                }
            }
        }
    }
    await MainActor.run {
        model.isLoading = false
    }
}

let model = FeedViewModel()
print(model.render(), model.isLoading)
await refresh(copy model, pages: [1, 2])
print(model.render(), model.isLoading)
await refresh(copy model, pages: [4, 3, 5])
print(model.render(), model.isLoading)

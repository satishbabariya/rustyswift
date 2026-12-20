struct CrawlConfig: Sendable {
    var maxDepth: Int
    var maxPages: Int
    var concurrency: Int
}

struct CrawledPage: Sendable {
    let url: String
    let title: String
    let depth: Int
    let words: Int
    let links: [String]
}

enum CrawlEvent: Sendable {
    case queued(String, depth: Int)
    case fetched(String, depth: Int)
    case failed(String, FetchError)
    case skipped(String)

    var kind: String {
        switch self {
        case .queued: return "queued"
        case .fetched: return "fetched"
        case .failed: return "failed"
        case .skipped: return "skipped"
        }
    }

    var fetchedDepth: Int? {
        if case .fetched(_, let d) = self { return d }
        return nil
    }
}

struct CrawlReport: Sendable {
    var pages: [CrawledPage] = []
    var failures: [String: FetchError] = [:]
    var skipped = 0
    var cancelled = false
}

/// The set of URLs seen so far and the pages fetched: shared by all fetch tasks.
actor Frontier {
    private var seen: Set<String> = []
    private var report = CrawlReport()
    let limit: Int

    init(limit: Int) { self.limit = limit }

    /// Claims `url` for fetching: false when it was seen before or the page limit is reached.
    func claim(_ url: String) -> Bool {
        if seen.contains(url) { return false }
        if seen.count >= limit {
            report.skipped += 1
            return false
        }
        seen.insert(url)
        return true
    }

    func record(_ page: CrawledPage) { report.pages.append(page) }
    func fail(_ url: String, _ e: FetchError) { report.failures[url] = e }
    func markCancelled() { report.cancelled = true }
    var result: CrawlReport { report }
}

final class Crawler: Sendable {
    let web: SimulatedWeb
    let config: CrawlConfig

    init(web: SimulatedWeb, config: CrawlConfig) {
        self.web = web
        self.config = config
    }

    func crawl(from root: String, events: AsyncStream<CrawlEvent>.Continuation?) async -> CrawlReport {
        let frontier = Frontier(limit: config.maxPages)
        var level = [root]
        var depth = 0
        while !level.isEmpty && depth <= config.maxDepth {
            if Task.isCancelled {
                await frontier.markCancelled()
                break
            }
            var claimed: [String] = []
            for url in level where await frontier.claim(url) {
                claimed.append(url)
                events?.yield(.queued(url, depth: depth))
            }
            let next = await fetchLevel(claimed, depth: depth, frontier: frontier, events: events)
            level = next.sorted()
            depth += 1
        }
        return await frontier.result
    }

    /// Fetches one level of the crawl, at most `concurrency` pages at a time; returns the links
    /// found, without duplicates.
    private func fetchLevel(_ urls: [String], depth: Int, frontier: Frontier,
                            events: AsyncStream<CrawlEvent>.Continuation?) async -> Set<String> {
        var found: Set<String> = []
        var pending = urls[...]
        await withTaskGroup(of: [String].self) { group in
            var running = 0
            while running < config.concurrency, let url = pending.popFirst() {
                group.addTask { [frontier, events] in await self.fetchOne(url, depth: depth, frontier: frontier, events: events) }
                running += 1
            }
            while let links = await group.next() {
                found.formUnion(links)
                if let url = pending.popFirst() {
                    group.addTask { [frontier, events] in await self.fetchOne(url, depth: depth, frontier: frontier, events: events) }
                }
            }
        }
        return found
    }

    private func fetchOne(_ url: String, depth: Int, frontier: Frontier,
                          events: AsyncStream<CrawlEvent>.Continuation?) async -> [String] {
        do {
            let page = try await web.fetch(url)
            await frontier.record(CrawledPage(url: url, title: page.title, depth: depth, words: page.words, links: page.links))
            events?.yield(.fetched(url, depth: depth))
            return page.links
        } catch {
            await frontier.fail(url, error)
            events?.yield(.failed(url, error))
            return []
        }
    }
}

enum Stats {
    static func totalWords(_ pages: [CrawledPage]) async -> Int {
        pages.reduce(0) { $0 + $1.words }
    }

    static func longest(_ pages: [CrawledPage]) async -> CrawledPage? {
        pages.max { $0.words < $1.words }
    }

    static func inboundLinks(_ pages: [CrawledPage]) async -> [(String, Int)] {
        var counts: [String: Int] = [:]
        for p in pages {
            for l in Set(p.links) { counts[l, default: 0] += 1 }
        }
        return counts.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }
    }
}

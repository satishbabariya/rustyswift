struct Page: Sendable {
    let url: String
    let title: String
    let links: [String]
    let words: Int
}

enum FetchError: Error, Equatable, CustomStringConvertible {
    case notFound(String)
    case forbidden(String)
    case timeout(String)

    var description: String {
        switch self {
        case .notFound(let u): return "404 \(u)"
        case .forbidden(let u): return "403 \(u)"
        case .timeout(let u): return "timeout \(u)"
        }
    }
}

/// The "network": a fixed set of pages, with some that are forbidden or slow.
struct SimulatedWeb: Sendable {
    private let pages: [String: Page]
    let forbidden: Set<String>
    let slow: Set<String>

    init(pages: [Page], forbidden: Set<String>, slow: Set<String>) {
        var byURL: [String: Page] = [:]
        for p in pages { byURL[p.url] = p }
        self.pages = byURL
        self.forbidden = forbidden
        self.slow = slow
    }

    func fetch(_ url: String) async throws(FetchError) -> Page {
        // every fetch suspends, like real I/O
        await Task.yield()
        if slow.contains(url) {
            await Task.yield()
            await Task.yield()
        }
        if forbidden.contains(url) { throw .forbidden(url) }
        guard let p = pages[url] else { throw .notFound(url) }
        return p
    }
}

/// A fetcher that fails a few times before it succeeds.
actor FlakyFetcher {
    private let failuresBeforeSuccess: Int
    private(set) var attempts = 0

    init(failuresBeforeSuccess: Int) {
        self.failuresBeforeSuccess = failuresBeforeSuccess
    }

    func fetch(_ url: String) throws -> String {
        attempts += 1
        if attempts <= failuresBeforeSuccess {
            throw FetchError.timeout(url)
        }
        return "\(url)#\(attempts)"
    }
}

func retry<T>(times: Int, _ body: () async throws -> T) async throws -> T {
    var lastError: (any Error)?
    for _ in 0..<times {
        do {
            return try await body()
        } catch {
            lastError = error
        }
    }
    throw lastError!
}

extension String {
    func padded(_ n: Int) -> String {
        count >= n ? self : self + String(repeating: " ", count: n - count)
    }
}

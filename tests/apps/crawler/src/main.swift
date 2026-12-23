// A simulated web crawler: an actor-guarded frontier, task groups fetching pages
// concurrently, `async let` for independent work, an AsyncStream of crawl events,
// typed errors and cancellation. Output is ordered so it does not depend on scheduling.

let web = SimulatedWeb(pages: [
    Page(url: "/", title: "Home", links: ["/about", "/blog", "/shop"], words: 120),
    Page(url: "/about", title: "About us", links: ["/", "/team"], words: 340),
    Page(url: "/team", title: "Team", links: ["/about", "/team/ana", "/team/bo"], words: 90),
    Page(url: "/team/ana", title: "Ana", links: ["/team"], words: 45),
    Page(url: "/team/bo", title: "Bo", links: ["/team", "/missing"], words: 51),
    Page(url: "/blog", title: "Blog", links: ["/blog/1", "/blog/2", "/blog/3"], words: 60),
    Page(url: "/blog/1", title: "Hello", links: ["/blog"], words: 800),
    Page(url: "/blog/2", title: "Actors", links: ["/blog", "/blog/1"], words: 1250),
    Page(url: "/blog/3", title: "Drafts", links: ["/private"], words: 10),
    Page(url: "/shop", title: "Shop", links: ["/shop/cart", "/"], words: 200),
    Page(url: "/shop/cart", title: "Cart", links: ["/shop/checkout"], words: 30),
    Page(url: "/shop/checkout", title: "Checkout", links: [], words: 25),
], forbidden: ["/private"], slow: ["/blog/2"])

let config = CrawlConfig(maxDepth: 3, maxPages: 50, concurrency: 3)
let crawler = Crawler(web: web, config: config)

let (stream, continuation) = AsyncStream.makeStream(of: CrawlEvent.self)
let collector = Task { () -> [CrawlEvent] in
    var events: [CrawlEvent] = []
    for await e in stream { events.append(e) }
    return events
}

let report = await crawler.crawl(from: "/", events: continuation)
continuation.finish()
let events = await collector.value

print("== pages (\(report.pages.count))")
for p in report.pages.sorted(by: { $0.url < $1.url }) {
    print("\(p.url.padded(16)) depth \(p.depth)  \(p.title.padded(10)) \(p.words) words")
}
print("== failures")
for (url, err) in report.failures.sorted(by: { $0.key < $1.key }) {
    print("\(url): \(err)")
}

print("== events")
let counts = events.reduce(into: [String: Int]()) { $0[$1.kind, default: 0] += 1 }
for k in counts.keys.sorted() { print(k, counts[k]!) }
let depths = Dictionary(grouping: events.compactMap(\.fetchedDepth), by: { $0 })
for d in depths.keys.sorted() { print("depth \(d): \(depths[d]!.count) fetched") }

print("== stats")
async let words = Stats.totalWords(report.pages)
async let longest = Stats.longest(report.pages)
async let linkHisto = Stats.inboundLinks(report.pages)
let (w, l, h) = await (words, longest, linkHisto)
print("total words:", w)
if let l { print("longest:", l.title, l.words) }
for (url, n) in h.prefix(3) { print("most linked: \(url) <- \(n)") }

print("== limited crawl")
let small = Crawler(web: web, config: CrawlConfig(maxDepth: 1, maxPages: 3, concurrency: 2))
let r2 = await small.crawl(from: "/", events: nil)
print("pages:", r2.pages.map(\.url).sorted())
print("skipped by limit:", r2.skipped)

print("== cancelled crawl")
let slowCrawler = Crawler(web: web, config: CrawlConfig(maxDepth: 3, maxPages: 50, concurrency: 1))
let task = Task { await slowCrawler.crawl(from: "/blog/2", events: nil) }
task.cancel()
let r3 = await task.value
print("cancelled:", r3.cancelled, "pages:", r3.pages.count)

print("== retry")
let flaky = FlakyFetcher(failuresBeforeSuccess: 2)
do {
    let page = try await retry(times: 3) { try await flaky.fetch("/flaky") }
    print("fetched \(page) after \(await flaky.attempts) attempts")
} catch {
    print("gave up: \(error)")
}
let hopeless = FlakyFetcher(failuresBeforeSuccess: 10)
do {
    _ = try await retry(times: 2) { try await hopeless.fetch("/never") }
} catch {
    print("gave up: \(error) after \(await hopeless.attempts) attempts")
}

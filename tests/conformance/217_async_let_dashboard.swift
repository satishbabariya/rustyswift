// Fan-out and fan-in with `async let`: a dashboard loads several independent parts at once
// and combines them. Each part takes a different number of steps; the combined page is the
// same whatever order they finish in. A failing part makes the whole load throw.
struct Profile {
    let name: String
    let joined: Int
}

enum LoadError: Error {
    case missing(String)
}

func loadProfile(_ user: Int) async throws -> Profile {
    try await Task.sleep(nanoseconds: 2_000_000)
    if user == 0 { throw LoadError.missing("profile") }
    return Profile(name: "user\(user)", joined: 2015 + user)
}

func loadPosts(_ user: Int) async -> [String] {
    await Task.yield()
    var posts: [String] = []
    for i in 0..<user {
        posts.append("post \(i + 1)")
    }
    return posts
}

func loadFollowers(_ user: Int) async -> Int {
    try? await Task.sleep(nanoseconds: 1_000_000)
    return user * 37 % 100
}

func dashboard(for user: Int) async throws -> String {
    async let profile = loadProfile(user)
    async let posts = loadPosts(user)
    async let followers = loadFollowers(user)
    let (p, ps, f) = try await (profile, posts, followers)
    return "\(p.name) (since \(p.joined)): \(ps.count) posts, \(f) followers, latest: \(ps.last ?? "none")"
}

for user in [3, 1, 0, 5] {
    do {
        print(try await dashboard(for: user))
    } catch LoadError.missing(let part) {
        print("user \(user): missing \(part)")
    }
}

// fan-in of a computed list: sums of disjoint ranges, added in the parent
func rangeSum(_ lo: Int, _ hi: Int) async -> Int {
    var total = 0
    for i in lo..<hi {
        total += i
    }
    await Task.yield()
    return total
}

async let a = rangeSum(0, 250)
async let b = rangeSum(250, 500)
async let c = rangeSum(500, 750)
async let d = rangeSum(750, 1000)
let total = await a + b + c + d
print("sum 0..<1000 =", total, total == 999 * 1000 / 2)

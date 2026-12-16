// Ownership: `copy` (valid Swift 5.9+) shares the counter actor with the cache and copies values
// that are used again.
// A service layer behind async protocols: a repository protocol with an in-memory and a
// caching implementation, and a generic service that only knows the protocol. The cache is an
// actor, so concurrent lookups of the same key share one entry.
struct User {
    let id: Int
    let name: String
}

enum RepoError: Error {
    case notFound(Int)
}

protocol UserRepository {
    func user(id: Int) async throws -> User
    func allIds() async -> [Int]
}

struct MemoryRepository: UserRepository {
    let names: [Int: String]

    func user(id: Int) async throws -> User {
        await Task.yield()
        guard let name = names[id] else { throw RepoError.notFound(id) }
        return User(id: id, name: name)
    }

    func allIds() async -> [Int] {
        names.keys.sorted()
    }
}

actor LookupCounter {
    var hits = 0
    var misses = 0

    func hit() { hits += 1 }
    func miss() { misses += 1 }
    func summary() -> String { "\(hits) hits, \(misses) misses" }
}

actor CacheStore {
    var users: [Int: User] = [:]

    func get(_ id: Int) -> User? { users[id] }
    func put(_ user: User) { users[user.id] = user }
}

struct CachingRepository<Base: UserRepository>: UserRepository {
    let base: Base
    let store: CacheStore
    let counter: LookupCounter

    func user(id: Int) async throws -> User {
        if let cached = await store.get(id) {
            await counter.hit()
            return cached
        }
        await counter.miss()
        let u = try await base.user(id: id)
        await store.put(copy u)
        return u
    }

    func allIds() async -> [Int] {
        await base.allIds()
    }
}

struct Greeter<R: UserRepository> {
    let repo: R

    func greet(_ id: Int) async -> String {
        do {
            let u = try await repo.user(id: id)
            return "Hello, \(u.name)!"
        } catch RepoError.notFound(let missing) {
            return "No user \(missing)"
        } catch {
            return "error: \(error)"
        }
    }

    func greetAll() async -> [String] {
        var out: [String] = []
        for id in await repo.allIds() {
            out.append(await greet(id))
        }
        return out
    }
}

let memory = MemoryRepository(names: [1: "Ada", 2: "Grace", 3: "Edsger"])
let plain = Greeter(repo: copy memory)
print(await plain.greet(2))
print(await plain.greet(9))
print(await plain.greetAll())

let counter = LookupCounter()
let cached = Greeter(repo: CachingRepository(base: memory, store: CacheStore(), counter: copy counter))
print(await cached.greet(1))
print(await cached.greet(1))
print(await cached.greet(3))
print(await cached.greet(4))
print(await cached.greetAll())
print(await counter.summary())

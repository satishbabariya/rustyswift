// Casts inside a case's payload pattern: `.failure(let e as E)`, `.x(is T)`, on errors and
// class references.
struct Timeout: Error { let seconds: Int }
enum NetError: Error { case refused }

class Animal { func name() -> String { "animal" } }
final class Dog: Animal { override func name() -> String { "dog" } }
final class Cat: Animal { override func name() -> String { "cat" } }

enum Event {
    case adopted(Animal, by: String)
    case failed(Error)
}

func describe(_ r: Result<Int, Error>) -> String {
    switch r {
    case .success(let v): return "ok \(v)"
    case .failure(let t as Timeout): return "timeout \(t.seconds)s"
    case .failure(is NetError): return "network"
    case .failure: return "other"
    }
}

struct Odd: Error {}
print(describe(.success(1)), describe(.failure(Timeout(seconds: 3))), describe(.failure(NetError.refused)), describe(.failure(Odd())))

let events: [Event] = [.adopted(Dog(), by: "ana"), .adopted(Cat(), by: "bo"), .failed(Timeout(seconds: 9)), .failed(Odd())]
for e in events {
    switch e {
    case .adopted(let d as Dog, let who):
        print(who, "adopted a", d.name())
    case .adopted(is Cat, by: let who):
        print(who, "adopted a cat")
    case .adopted(_, let who):
        print(who, "adopted something")
    case .failed(let t as Timeout):
        print("failed after", t.seconds)
    case .failed(let other):
        print("failed:", other is Timeout)
    }
}

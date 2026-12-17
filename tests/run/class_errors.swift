// Classes that conform to Error (and Codable, a marker), with and without subclasses: thrown,
// caught by class (a subclass's object matches), cast from `any Error`, typed throws, printed.
class Failure: Error, Codable {
    let code: Int
    init(code: Int) { self.code = code }
}
final class Timeout: Failure {}
final class Plain: Error, CustomStringConvertible { var description: String { "plain!" } }
func work(_ n: Int) throws -> Int {
    if n == 1 { throw Failure(code: 1) }
    if n == 2 { throw Timeout(code: 2) }
    if n == 3 { throw Plain() }
    return n
}
for n in 0...3 {
    do {
        print(try work(n))
    } catch let t as Timeout {
        print("timeout", t.code)
    } catch let f as Failure {
        print("failure", f.code)
    } catch {
        print("other", error)
    }
}
do { _ = try work(2) } catch is Failure { print("is failure") } catch {}
do { _ = try work(1) } catch {
    if let f = error as? Failure { print("as?", f.code, error is Timeout) }
    print(error)
}

// a value of the base type holding a subclass's object
func pick(_ n: Int) -> Failure { n > 0 ? Timeout(code: n) : Failure(code: n) }
func rethrowing(_ n: Int) throws { let f = pick(n); throw f }
do { try rethrowing(3) } catch let t as Timeout { print("timeout", t.code) } catch { print("other") }
print((try? rethrowing(0)) == nil)

// typed throws: the reference itself
func typed() throws(Failure) { throw Timeout(code: 7) }
do { try typed() } catch { print("typed", error.code, error is Timeout) }

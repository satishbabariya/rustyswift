extension Int { func n() -> Int { self } }
extension Int { func n() -> Int { 2 } }
extension [Int] { func total() -> Int { 0 } }
extension String: Error {}
extension Array where Element: Equatable { func dup() -> Bool { false } }
extension Optional { func orZero() -> Int { 0 } }
print(1.n(), [1].total(), [1].dup(), Optional<Int>.none.orZero())

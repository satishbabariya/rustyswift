struct SystemRandomNumberGenerator { let value: Int }
func read(_ g: SystemRandomNumberGenerator) -> Int { g.value }
print(read(SystemRandomNumberGenerator(value: 4)))
let d = [1: 1]
print(d.reduce("x") { acc, _ in acc + acc })
print(d.reduce("") { $0 + "\($1.key)" })

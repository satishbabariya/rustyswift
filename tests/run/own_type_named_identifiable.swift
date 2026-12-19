struct Identifiable { let id: Int }
func read(_ x: Identifiable) -> Int { x.id }
print(read(Identifiable(id: 9)))

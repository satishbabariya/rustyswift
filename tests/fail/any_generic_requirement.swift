// error: member 'scaled' of 'any Shape' is not supported in rustyswift: it is generic
// not-error: E0038
protocol Shape {
    func scaled<T: Equatable>(_ by: T) -> Int
}

struct Square: Shape {
    func scaled<T: Equatable>(_ by: T) -> Int { 1 }
}

let s: any Shape = Square()
print(s.scaled(2))

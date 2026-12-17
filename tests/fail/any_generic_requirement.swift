// error: a protocol with a generic requirement ('scaled') cannot be used as 'any Shape' yet
// not-error: E0038
protocol Shape {
    func scaled<T: Equatable>(_ by: T) -> Int
}

struct Square: Shape {
    func scaled<T: Equatable>(_ by: T) -> Int { 1 }
}

let s: any Shape = Square()
print(s.scaled(2))

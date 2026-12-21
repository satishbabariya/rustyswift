// error: passing a value of type 'any Cache' for a generic parameter is not supported in rustyswift
// not-error: unreachable
protocol Cache: AnyObject {
    func echo<T>(_ x: T) -> T
}
final class Mem: Cache {
    func echo<T>(_ x: T) -> T { x }
}
func run<C: Cache>(_ c: C) { print(c.echo(5)) }
func viaAny(_ c: any Cache) { run(c) }
viaAny(Mem())

// error: overriding the `async` `class func` `bump(_:)` with an `inout` parameter is not supported in rustyswift yet
// not-error: overriding the `async` `class func` `load()`
// What rustyswift does not support yet among type members (#553): Swift compiles all of it.
// An `async` `class func` is overridden (its slot returns a boxed future), but not one with an
// `inout` parameter.
class Shape {
    required init() {}
    class func load() async -> String { "shape" }
    class func bump(_ n: inout Int) async { n += 1 }
}
class Tri: Shape {
    override class func load() async -> String { "tri" }
    override class func bump(_ n: inout Int) async { n += 3 }
}

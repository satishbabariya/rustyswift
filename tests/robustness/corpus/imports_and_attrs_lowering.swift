// imports_and_attrs.swift with every line that has a syntax error removed, so the rest reaches the lowering
import Foundation
import Swift
@main struct App { static func main() {} }
@derive(Nope) struct S {}
@inline(__always) func f() {}
@derive(Clone, Copy) struct C { var s: String }

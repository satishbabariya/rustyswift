// error-at: y.swift:4
// error: invalid redeclaration of `count`
// Two files declare the same internal global; `private` ones may share a name (#240).
var count = 2
func b() -> Int { count }

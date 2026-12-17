import Geometry

// Internal declarations of Geometry are not visible here.
// error-at: main.swift:7
// error: property `label` of `Geometry.Point` is inaccessible due to its protection level
let p = Point(x: 1, y: 2)
print(p.label)
// error-at: main.swift:10
// error: cannot find function `scale` in this scope
print(scale())

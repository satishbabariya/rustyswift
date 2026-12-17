// A program's own `@deprecated` item warns at each use, through rustc's `deprecated` lint, and
// `@allow(deprecated)` silences it inside a declaration.
@deprecated(note: "use `area(width:height:)`")
func oldArea(_ w: Int, _ h: Int) -> Int { w * h }

func area(width: Int, height: Int) -> Int { width * height }

@allow(deprecated)
func quiet() -> Int { oldArea(2, 3) }

print(oldArea(4, 5))
print(area(width: 4, height: 5))
print(quiet())
// warning: use of deprecated function `oldArea`: use `area(width:height:)`
// warning: `@allow(deprecated)` on a declaration silences this warning inside it

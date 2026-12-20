// A protocol declared twice is one error, named as the program names it (the lowering's helper
// trait `__TsClone_Named` is defined twice too).
// error: the name `Named` is defined multiple times
// error: aborting due to 1 previous error
// not-error: __TsClone
protocol Named { var name: String { get } }
protocol Named { var name: String { get } }
struct S: Named { var name: String }
let all: [any Named] = [S(name: "a")]
print(all.map { $0.name })

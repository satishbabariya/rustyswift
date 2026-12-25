struct P { var x: Int }
enum Cmd { case push(Int), add }
enum Mode { case fast, slow; static let normal = Mode.slow }
func run(_ ps: [P]) { print("P", ps.count) }
func run(_ cs: [Cmd]) { print("Cmd", cs.count) }
func run(_ ms: Set<Mode>) { print("Mode", ms.count) }
run([.push(1), .add])
run([P(x: 1)])
run([.fast, .normal])
func one(_ p: P) { print("p") }
func one(_ c: Cmd) { print("c") }
one(.add)
one(.push(3))

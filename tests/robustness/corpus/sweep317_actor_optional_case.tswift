enum Status { case ready, busy(Int) }
actor Machine {
    var status: Status? = .busy(2)
    func tick() -> Status? {
        if case .busy(let n) = status { status = n > 1 ? .busy(n - 1) : .ready }
        else if case .ready = status { status = nil }
        return status
    }
}
let m = Machine()
for _ in 0..<4 {
    let s = await m.tick()
    switch s { case .busy(let n): print("busy", n); case .ready: print("ready"); case nil: print("off") }
}

class Component: CustomStringConvertible {
    weak var owner: Entity?
    var enabled = true
    class var kind: String { "component" }
    var description: String { "\(Self.kind)" }
    func tick(_ dt: Double) {}
}

final class Position: Component {
    var x: Double, y: Double
    init(_ x: Double, _ y: Double) { self.x = x; self.y = y }
    override class var kind: String { "position" }
    override var description: String { "pos(\(x), \(y))" }
}

final class Velocity: Component {
    var dx: Double, dy: Double
    init(_ dx: Double, _ dy: Double) { self.dx = dx; self.dy = dy }
    override class var kind: String { "velocity" }
    override var description: String { "vel(\(dx), \(dy))" }
}

class Health: Component {
    var hp: Int
    let maxHP: Int
    init(_ hp: Int) { self.hp = hp; self.maxHP = hp }
    override class var kind: String { "health" }
    var alive: Bool { hp > 0 }
    func damage(_ n: Int) { hp = max(0, hp - n) }
    override var description: String { "hp \(hp)/\(maxHP)" }
}

final class Shield: Health {
    var absorb: Int
    init(_ hp: Int, absorb: Int) { self.absorb = absorb; super.init(hp) }
    override class var kind: String { "shield" }
    override func damage(_ n: Int) {
        let taken = max(0, n - absorb)
        absorb = max(0, absorb - n / 2)
        super.damage(taken)
    }
    override var description: String { super.description + " [shield \(absorb)]" }
}

final class Regen: Component {
    var rate: Double
    private var acc = 0.0
    init(rate: Double) { self.rate = rate }
    override class var kind: String { "regen" }
    override func tick(_ dt: Double) {
        acc += rate * dt
        guard let h = owner?.get(Health.self) ?? owner?.get(Shield.self), acc >= 1 else { return }
        let whole = Int(acc)
        acc -= Double(whole)
        h.hp = min(h.maxHP, h.hp + whole)
    }
}

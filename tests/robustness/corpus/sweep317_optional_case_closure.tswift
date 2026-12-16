enum Ev { case key(Character), click(Int, Int), none }
let evs: [Ev?] = [.key("a"), nil, .click(1, 2), Ev.none]
let keys = evs.compactMap { e -> Character? in
    if case .key(let c) = e { return c }
    return nil
}
let clicks = evs.filter { if case .click = $0 { return true } else { return false } }.count
print(keys, clicks)

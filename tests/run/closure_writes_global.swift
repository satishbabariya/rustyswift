final class S { var onChange: ((Int) -> Void)? }
let s = S()
var events: [String] = []
s.onChange = { events.append("x \($0)") }
s.onChange?(1)
s.onChange?(2)
print(events)

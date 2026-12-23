// A missing `,` in a list: "expected `,` separator" at the end of the last element, as Swift
// reports it, also when the list is unclosed and the next line starts a statement.
// error: separator_position.swift:6:17
// error: separator_position.swift:8:15
// error: expected `,` separator
let pair = (1, 2
print(pair)
let n = max(1 2)
print(n)

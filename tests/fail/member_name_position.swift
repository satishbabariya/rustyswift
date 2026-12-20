// A `.` with no member name after it, or with whitespace before the name: reported at the dot,
// with Swift's wording.
// error: member_name_position.swift:8:11
// error: extraneous whitespace after `.` is not permitted
// error: member_name_position.swift:9:11
// error: expected member name following `.`
let xs = [3, 1, 2]
let a = xs. sorted()
let b = xs.
print(a, b)

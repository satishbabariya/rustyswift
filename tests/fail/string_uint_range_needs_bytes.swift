// error: cannot subscript a value of type `str` with an argument of type `RangeFrom<UInt>`
// error: slice by bytes with `s[bytes: r]`
// not-error: usize
// An integer range on a String counts characters, so a range of byte offsets from `find` needs
// the explicit `bytes:` label (#440)
let line = "INFO http GET /users"
let at = line.find("http").unwrap()
print(line[at...])

// A Result holding a Rust std error prints the way Swift prints a Result: success(7),
// failure(<the error's Debug form>); print(error) alone shows its Display text (#427).
let v: Result<Int, std.num.ParseIntError> = "7".parse()
print(v)
let w: Result<Int, std.num.ParseIntError> = "x".parse()
print(w)
let r = std.fs.read_to_string("/no/such/file")
print(r)
switch r {
case .success(let s): print(s)
case .failure(let e): print(e, e.kind(), [e.kind()])
}
let b: Result<Bool, std.str.ParseBoolError> = "true".parse()
print(b, [v])
print("\(w)")

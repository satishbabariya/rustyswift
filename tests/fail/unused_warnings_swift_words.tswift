// error: immutable value 'unused' was never used; consider replacing with '_' or removing it
// error: variable 'written' was written to, but never read
// error: cannot find value `missing` in this scope
// not-error: unused variable
// not-error: prefix it with an underscore
// not-error: is redundant
enum Event { case key(code: Int, shift: Bool) }
func handle(_ e: Event, _ n: Int?) -> Int {
    let unused = 3
    var written = 1
    written = 2
    switch e {
    case let .key(code, shift) where shift:
        return code
    case .key(let code, _):
        if let n, n > code { return 0 }
        return code
    }
}
print(handle(.key(code: 1, shift: true), 4), missing)

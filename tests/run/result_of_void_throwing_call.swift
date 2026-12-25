enum E: Error { case a }
func f() throws { throw E.a }
let r = Result { try f() }
if case .failure(let e) = r { print((e as? E) as Any) }
let r2: Result<Void, Error> = Result { try f() }
if case .failure(let e) = r2 { print((e as? E) as Any) }
switch r2 { case .failure(let e): print(e is E); case .success: break }

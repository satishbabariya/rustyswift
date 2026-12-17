// error: expression is 'async' but is not marked with 'await'
// not-error: Future
// not-error: poll
let t = Task { 42 }
print(t.value)

# an open document's outline follows the editor's text, saved or not, with syntax errors or not;
# after `didClose` it is the file on disk again
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.tswift","languageId":"tswift","version":1,"text":"$TEXT(main.tswift)"}}}
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
<- {"id":2,"result":[{"name":"onDisk","kind":12,"detail":"()"}]}
-> {"method":"textDocument/didChange","params":{"textDocument":{"uri":"$ROOT/main.tswift","version":2},"contentChanges":[{"text":"struct Edited {\n  func half( {\n}\nfunc after(x: Int) -> Int { x }\n"}]}}
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
# the unclosed parameter list leaves the struct open, so `after` is recovered as its member
<- {"id":3,"result":[{"name":"Edited","kind":23,"children":[{"name":"half","kind":6},{"name":"after","kind":6,"detail":"(x: Int) -> Int","selectionRange":{"start":{"line":3,"character":5}}}]}]}
-> {"method":"textDocument/didClose","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
<- {"id":4,"result":[{"name":"onDisk"}]}
-> {"method":"shutdown"}
<- {"id":5,"result":null}
-> {"method":"exit"}
exit 0

# needs-compiler
# after a check, references and rename follow rustc's resolution: two methods named `bump`
# are told apart by their receivers' types
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
-> {"method":"textDocument/references","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":0,"character":17},"context":{"includeDeclaration":true}}}
<- {"id":2,"result":[{"range":{"start":{"line":0,"character":16}}},{"range":{"start":{"line":4,"character":8}}},{"range":{"start":{"line":4,"character":28}}}]}
-> {"method":"textDocument/rename","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":4,"character":19},"newName":"step"}}
<- {"id":3,"result":{"changes":{"$ROOT/main.swift":[{"range":{"start":{"line":1,"character":16},"end":{"line":1,"character":20}},"newText":"step"},{"range":{"start":{"line":4,"character":18},"end":{"line":4,"character":22}},"newText":"step"}]}}}
-> {"method":"shutdown"}
<- {"id":4,"result":null}
-> {"method":"exit"}
exit 0

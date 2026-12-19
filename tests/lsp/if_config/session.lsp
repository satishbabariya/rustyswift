# needs-compiler
# `#if` (conditional compilation): the editor checks a debug build, so `DEBUG` is set; an inactive
# branch is not type-checked, and the outline and navigation see only the active declarations
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"definitionProvider":true}}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
# the outline: the active `mode()` and `m`
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"id":2,"result":[{"name":"mode","kind":12,"range":{"start":{"line":1,"character":0},"end":{"line":1,"character":33}},"selectionRange":{"start":{"line":1,"character":5},"end":{"line":1,"character":9}},"detail":"() -> String"},{"name":"m","kind":14,"range":{"start":{"line":8,"character":0},"end":{"line":8,"character":14}},"selectionRange":{"start":{"line":8,"character":4},"end":{"line":8,"character":5}}}]}
# `mode` in `let m = mode()`: the active declaration
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":8,"character":9}}}
<- {"id":3,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":1,"character":5},"end":{"line":1,"character":9}}}}
-> {"method":"shutdown"}
<- {"id":4,"result":null}
-> {"method":"exit"}
exit 0

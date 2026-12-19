# needs-compiler
# Property wrappers on locals: a check, then definition and hover on the wrapped variable's uses
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"definitionProvider":true,"hoverProvider":true}}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
# `level` in `level += 20`: its declaration
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":16,"character":5}}}
<- {"id":2,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":15,"character":25},"end":{"line":15,"character":30}}}}
# hover: the wrapped value's type, not the wrapper's
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":16,"character":5}}}
<- {"id":3,"result":{"contents":{"value":"```rustyswift\nvar level: Int\n```"}}}
# `level` in `return level + …`
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":17,"character":12}}}
<- {"id":4,"result":{"contents":{"value":"```rustyswift\nvar level: Int\n```"}}}
-> {"method":"shutdown"}
<- {"id":5,"result":null}
-> {"method":"exit"}
exit 0

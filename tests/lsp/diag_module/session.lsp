# needs-compiler
# a package's src/ is one module: saving main.swift reports the error in square.swift, and
# every file of the module gets a list (empty for main.swift); fixing it clears the list
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/src/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/main.swift","diagnostics":[]}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/square.swift","diagnostics":[{"severity":1,"code":"E0425","range":{"start":{"line":2,"character":32},"end":{"line":2,"character":35}}}]}}
copy square_fixed.swift src/square.swift
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/src/square.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/main.swift","diagnostics":[]}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/square.swift","diagnostics":[]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

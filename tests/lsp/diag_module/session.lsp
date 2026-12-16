# needs-compiler
# a package's src/ is one module: saving main.tswift reports the error in square.tswift, and
# every file of the module gets a list (empty for main.tswift); fixing it clears the list
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/src/main.tswift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/main.tswift","diagnostics":[]}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/square.tswift","diagnostics":[{"severity":1,"code":"E0425","range":{"start":{"line":2,"character":32},"end":{"line":2,"character":35}}}]}}
copy square_fixed.tswift src/square.tswift
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/src/square.tswift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/main.tswift","diagnostics":[]}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/src/square.tswift","diagnostics":[]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

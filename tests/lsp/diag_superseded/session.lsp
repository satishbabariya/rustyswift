# needs-compiler
# env RUSTYSWIFTC=./slow.sh
# env REAL_RUSTYSWIFTC=$RUSTYSWIFTC
# a save while the module's check runs kills that check; only the latest result is published,
# and the killed check leaves nothing behind
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
sleep 300
copy second.swift main.swift
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[{"code":"E0308","range":{"start":{"line":0,"character":14}}}]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

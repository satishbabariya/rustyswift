# needs-compiler
# env TSWIFTC=./slow.sh
# env REAL_TSWIFTC=$TSWIFTC
# a save while the module's check runs kills that check; only the latest result is published,
# and the killed check leaves nothing behind
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
sleep 300
copy second.tswift main.tswift
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.tswift","diagnostics":[{"code":"E0308","range":{"start":{"line":0,"character":14}}}]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

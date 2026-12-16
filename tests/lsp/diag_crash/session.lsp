# needs-compiler
# env TSWIFTC=./crash.sh
# env TSWIFT_SYSROOT=/nonexistent
# a compiler that crashes gives one diagnostic at the top of the file, not silence
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.tswift","diagnostics":[{"severity":1,"range":{"start":{"line":0,"character":0}},"message":"the compiler failed:\nthread 'rustc' panicked at boom"}]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

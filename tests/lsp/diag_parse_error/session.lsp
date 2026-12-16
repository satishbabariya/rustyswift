# needs-compiler
# a syntax error is reported by the same check, with its labels as related information
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.tswift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.tswift","diagnostics":[{"severity":1,"range":{"start":{"line":2,"character":0}},"message":"expected one of `,` or `)`, found end of file\nunexpected token","relatedInformation":[{"message":"expected one of `,` or `)`"},{"location":{"range":{"start":{"line":0,"character":8}}},"message":"unclosed `(` starts here"}]}]}}
-> {"method":"exit"}
exit 1

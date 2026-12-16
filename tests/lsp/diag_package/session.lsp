# needs-compiler
# a package's dependency is built first (it is not checked, it is compiled), then the package
# is checked against it; a test program of a library package sees the library
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/App/src/main.tswift"}}}
<- {"method":"window/logMessage","params":{"type":3,"message":"Compiling Geo ($PATH/Geo)"}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/App/src/main.tswift","diagnostics":[{"severity":1,"range":{"start":{"line":1,"character":8}}}]}}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/Geo/tests/uses_geo.tswift","languageId":"tswift","version":1,"text":"$TEXT(Geo/tests/uses_geo.tswift)"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/Geo/tests/uses_geo.tswift","diagnostics":[]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

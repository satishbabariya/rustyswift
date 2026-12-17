# needs-compiler
# a package's dependency is built first (it is not checked, it is compiled), then the package
# is checked against it; a test program of a library package sees the library
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"}}}
<- {"method":"window/logMessage","params":{"type":3,"message":"Compiling Geo ($PATH/Geo)"}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/App/src/main.swift","diagnostics":[{"severity":1,"range":{"start":{"line":1,"character":8}}}]}}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/Geo/tests/uses_geo.swift","languageId":"rustyswift","version":1,"text":"$TEXT(Geo/tests/uses_geo.swift)"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/Geo/tests/uses_geo.swift","diagnostics":[]}}
empty .cache/lsp
-> {"method":"exit"}
exit 1

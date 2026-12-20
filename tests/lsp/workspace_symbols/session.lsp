# workspace symbols: the declarations of every file under the workspace folder, matched by the
# query's characters in order, with their enclosing type
-> {"method":"initialize","params":{"rootUri":"$ROOT","capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"workspaceSymbolProvider":true}}}
-> {"method":"workspace/symbol","params":{"query":"area"}}
<- {"id":2,"result":[{"name":"area","kind":6,"location":{"uri":"$ROOT/lib/shapes.swift","range":{"start":{"line":1,"character":9},"end":{"line":1,"character":13}}},"containerName":"Shape"},{"name":"area","kind":6,"location":{"uri":"$ROOT/lib/shapes.swift","range":{"start":{"line":6,"character":9}}},"containerName":"Circle"}]}
-> {"method":"workspace/symbol","params":{"query":"dscr"}}
<- {"id":3,"result":[{"name":"describe","kind":12,"location":{"uri":"$ROOT/main.swift"}}]}
# an open document's text counts, saved or not
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"func describeAll() {}\n"}}}
-> {"method":"workspace/symbol","params":{"query":"describe"}}
<- {"id":4,"result":[{"name":"describeAll","kind":12}]}
-> {"method":"shutdown"}
<- {"id":5,"result":null}
-> {"method":"exit"}
exit 0

# needs-compiler
# opening a file checks it; a save of the fixed file clears its diagnostics; no check leaves
# files behind
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"$TEXT(main.swift)"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[{"range":{"start":{"line":1,"character":11},"end":{"line":1,"character":14}},"severity":1,"source":"rustyswift","code":"E0308","message":"mismatched types\nexpected `Int`, found `String`","relatedInformation":[{"location":{"uri":"$ROOT/main.swift","range":{"start":{"line":0,"character":24},"end":{"line":0,"character":27}}},"message":"expected `Int` because of return type"}]},{"range":{"start":{"line":3,"character":4},"end":{"line":3,"character":10}},"severity":2,"message":"immutable value 'unused' was never used; consider replacing with '_' or removing it"}]}}
copy fixed.swift main.swift
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
empty .cache/lsp
-> {"method":"shutdown"}
<- {"id":2,"result":null}
-> {"method":"exit"}
exit 0

# needs-compiler
# an edited, unsaved buffer has no valid facts: definition and hover come from the parser
# (scopes, then the module's declarations; after a `.`, members), and hover shows no
# inferred type
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"$TEXT(main.swift)"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
-> {"method":"textDocument/didChange","params":{"textDocument":{"uri":"$ROOT/main.swift","version":2},"contentChanges":[{"text":"// edited\n$TEXT(main.swift)"}]}}
# `p` in `p.moved` (one line lower now)
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":8}}}
<- {"id":2,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":5,"character":4},"end":{"line":5,"character":5}}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":8}}}
<- {"id":3,"result":{"contents":{"value":"```rustyswift\nlet p\n```"}}}
# a member after `.`
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":11}}}
<- {"id":4,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":3,"character":9},"end":{"line":3,"character":14}}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":11}}}
<- {"id":5,"result":{"contents":{"value":"```rustyswift\nfunc moved(by d: Int) -> Point\n```"}}}
# a parameter, from inside the method body
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":3,"character":51}}}
<- {"id":6,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":3,"character":18},"end":{"line":3,"character":19}}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":3,"character":51}}}
<- {"id":7,"result":{"contents":{"value":"```rustyswift\nby d: Int\n```"}}}
# a type
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":5,"character":9}}}
<- {"id":8,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":1,"character":7},"end":{"line":1,"character":12}}}}
-> {"method":"shutdown"}
<- {"id":9,"result":null}
-> {"method":"exit"}
exit 0

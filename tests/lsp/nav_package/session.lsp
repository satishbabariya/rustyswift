# needs-compiler
# go to definition into a library package's source (a call of a type goes to the initializer
# it calls), and hover; a library type is written with its module, as diagnostics write it
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/App/src/main.swift","diagnostics":[]}}
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"},"position":{"line":1,"character":9}}}
<- {"id":2,"result":{"uri":"$ROOT/Geo/src/point.swift","range":{"start":{"line":2,"character":11},"end":{"line":2,"character":15}}}}
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"},"position":{"line":2,"character":8}}}
<- {"id":3,"result":{"uri":"$ROOT/Geo/src/point.swift","range":{"start":{"line":1,"character":15},"end":{"line":1,"character":16}}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"},"position":{"line":1,"character":4}}}
<- {"id":4,"result":{"contents":{"value":"```rustyswift\nlet p: Geo.Pt\n```"}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/App/src/main.swift"},"position":{"line":1,"character":9}}}
<- {"id":5,"result":{"contents":{"value":"```rustyswift\npublic init(x: Int)\n```"}}}
-> {"method":"exit"}
exit 1

# needs-compiler
# after a check without errors, definition and hover use the compiler's facts: rustc's
# resolution (a method, a field, a local) and its types, spelled the Swift way
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"definitionProvider":true,"hoverProvider":true}}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
# `moved` in `p.moved(by: 2)`
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":5,"character":11}}}
<- {"id":2,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":2,"character":9},"end":{"line":2,"character":14}}}}
# the field `x` in `q.x`
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":12}}}
<- {"id":3,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":1,"character":8},"end":{"line":1,"character":9}}}}
# `q` in `q.x`
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":10}}}
<- {"id":4,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":5,"character":4},"end":{"line":5,"character":5}}}}
# hover: an inferred constant, a method, a loop variable, an array
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":5,"character":4}}}
<- {"id":5,"result":{"contents":{"kind":"markdown","value":"```rustyswift\nlet q: Point\n```"},"range":{"start":{"line":5,"character":4},"end":{"line":5,"character":5}}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":5,"character":10}}}
<- {"id":6,"result":{"contents":{"value":"```rustyswift\nfunc moved(by d: Int) -> Point\n```"}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":7,"character":27}}}
<- {"id":7,"result":{"contents":{"value":"```rustyswift\nlet v: Int\n```"}}}
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":5}}}
<- {"id":8,"result":{"contents":{"value":"```rustyswift\nlet xs: [Int]\n```"}}}
# nothing to show on a keyword
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":4,"character":1}}}
<- {"id":9,"result":null}
-> {"method":"shutdown"}
<- {"id":10,"result":null}
-> {"method":"exit"}
exit 0

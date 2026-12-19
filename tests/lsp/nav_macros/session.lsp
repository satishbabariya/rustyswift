# needs-compiler
# Rust macros (`#vec(…)`, #427): a check, then definition and hover inside a macro's arguments
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"definitionProvider":true,"hoverProvider":true}}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
# `count` in `#vec(count, 20)`
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":1,"character":14}}}
<- {"id":2,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":0,"character":4},"end":{"line":0,"character":9}}}}
# hover: the vector a macro made
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":1,"character":4}}}
<- {"id":3,"result":{"contents":{"value":"```rustyswift\nlet v: [Int]\n```"}}}
# `count` in `#println`'s arguments
-> {"method":"textDocument/definition","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":2,"character":19}}}
<- {"id":4,"result":{"uri":"$ROOT/main.swift","range":{"start":{"line":0,"character":4},"end":{"line":0,"character":9}}}}
# nothing on the `#`
-> {"method":"textDocument/hover","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":3,"character":0}}}
<- {"id":5,"result":null}
-> {"method":"shutdown"}
<- {"id":6,"result":null}
-> {"method":"exit"}
exit 0

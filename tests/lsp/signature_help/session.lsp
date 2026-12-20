# signature help: the innermost call around the cursor (a method, through the receiver's
# type), the argument being typed; a struct's memberwise initializer; the standard library's
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"signatureHelpProvider":{"triggerCharacters":["(",","]}}}}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"$TEXT(main.swift)"}}}
-> {"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":7,"character":37}}}
<- {"id":2,"result":{"signatures":[{"label":"func distance(to other: Point, squared: Bool) -> Int","parameters":[{"label":"to other: Point"},{"label":"squared: Bool"}]}],"activeSignature":0,"activeParameter":1}}
-> {"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":7,"character":15}}}
<- {"id":3,"result":{"signatures":[{"label":"func add(_ a: Int, to b: Int) -> Int"}],"activeParameter":1}}
-> {"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":6,"character":20}}}
<- {"id":4,"result":{"signatures":[{"label":"init(x: Int, y: Int)","parameters":[{"label":"x: Int"},{"label":"y: Int"}]}],"activeParameter":1}}
-> {"method":"textDocument/didChange","params":{"textDocument":{"uri":"$ROOT/main.swift","version":2},"contentChanges":[{"text":"print(1, "}]}}
-> {"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":0,"character":9}}}
<- {"id":5,"result":{"signatures":[{"label":"func print(_ items: Any..., separator: String = \" \", terminator: String = \"\\n\")"}],"activeParameter":1}}
# outside a call
-> {"method":"textDocument/signatureHelp","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":0,"character":0}}}
<- {"id":6,"result":null}
-> {"method":"shutdown"}
<- {"id":7,"result":null}
-> {"method":"exit"}
exit 0

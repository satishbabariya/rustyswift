# needs-compiler
# completion after an edit uses the last check's types: `v` is the result of a generic
# `reduce`, which only the compiler knows is a Point; the edit (a line added after it) leaves
# the facts of `v`'s declaration valid
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{}}
-> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"method":"textDocument/publishDiagnostics","params":{"uri":"$ROOT/main.swift","diagnostics":[]}}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"$TEXT(main.swift)"}}}
-> {"method":"textDocument/didChange","params":{"textDocument":{"uri":"$ROOT/main.swift","version":2},"contentChanges":[{"text":"struct Point {\n    var x: Int\n    func moved(by d: Int) -> Point { Point(x: x + d) }\n}\n\nlet v = [1, 2].reduce(Point(x: 0)) { p, n in p.moved(by: n) }\nprint(v.x)\nv.\n"}]}}
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":7,"character":2}}}
<- {"id":2,"result":{"items":[{"label":"x","detail":"var x: Int"},{"label":"moved","detail":"func moved(by d: Int) -> Point"}]}}
-> {"method":"shutdown"}
<- {"id":3,"result":null}
-> {"method":"exit"}
exit 0

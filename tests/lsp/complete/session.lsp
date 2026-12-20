# completion from the buffer as typed, with no compiler: members after `.` (through a
# subscript's element, a type's static members, a dictionary, an array), names in scope, and
# the requirements a conformance still lacks
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"completionProvider":{"triggerCharacters":["."]}}}}
-> {"method":"textDocument/didOpen","params":{"textDocument":{"uri":"$ROOT/main.swift","languageId":"rustyswift","version":1,"text":"$TEXT(main.swift)"}}}
# `first.`: a Point's instance members, not its static ones
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":20,"character":10}}}
<- {"id":2,"result":{"isIncomplete":false,"items":[{"label":"x","kind":5,"detail":"var x: Int"},{"label":"y","kind":5},{"label":"moved","kind":2,"detail":"func moved(by d: Int) -> Point"}]}}
# `Point.`: the static member
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":21,"character":10}}}
<- {"id":3,"result":{"items":[{"label":"origin","kind":5,"detail":"static let origin"}]}}
# `names.up`: a dictionary's members starting with `up`
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":22,"character":12}}}
<- {"id":4,"result":{"items":[{"label":"updateValue","kind":2,"detail":"mutating func updateValue(_ value: Value, forKey key: Key) -> Value?"}]}}
# `points.fi`: the array's members starting with `fi`
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":23,"character":13}}}
<~ {"id":5,"result":{"items":[{"label":"filter"},{"label":"first","detail":"func first(where predicate: (Element) throws -> Bool) rethrows -> Element?"},{"label":"first","detail":"var first: Element?"},{"label":"firstIndex"}]}}
# `to`: the function itself, among names in scope
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":24,"character":6}}}
<- {"id":6,"result":{"items":[{"label":"total","kind":3,"detail":"func total(of points: [Point]) -> Int"}]}}
# a string literal's members
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":25,"character":23}}}
<- {"id":7,"result":{"items":[{"label":"uppercased","kind":2,"detail":"func uppercased() -> String"}]}}
# in the body of `Square: Shape`: Shape's requirements as stubs, and declaration keywords
-> {"method":"textDocument/completion","params":{"textDocument":{"uri":"$ROOT/main.swift"},"position":{"line":14,"character":4}}}
<~ {"id":8,"result":{"items":[{"label":"func area() -> Double","kind":15,"detail":"requirement of Shape","insertText":"func area() -> Double {\n\t$0\n}","insertTextFormat":2},{"label":"var name: String","kind":15},{"label":"func","kind":14}]}}
-> {"method":"shutdown"}
<- {"id":9,"result":null}
-> {"method":"exit"}
exit 0

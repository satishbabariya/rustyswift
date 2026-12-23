# references and rename within a package, by the syntactic fallback (no check has run): the
# property `count` in its type (declared, and used through implicit `self`), in another file of
# the module (inside an interpolation, and as the memberwise initializer's argument label) and
# in a test program of the package; not the word in a string
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"referencesProvider":true,"renameProvider":{"prepareProvider":true}}}}
-> {"method":"textDocument/references","params":{"textDocument":{"uri":"$ROOT/Counters/src/counter.swift"},"position":{"line":1,"character":17},"context":{"includeDeclaration":true}}}
<- {"id":2,"result":[{"uri":"$ROOT/Counters/src/counter.swift","range":{"start":{"line":1,"character":15},"end":{"line":1,"character":20}}},{"uri":"$ROOT/Counters/src/counter.swift","range":{"start":{"line":2,"character":34},"end":{"line":2,"character":39}}},{"uri":"$ROOT/Counters/src/report.swift","range":{"start":{"line":1,"character":16},"end":{"line":1,"character":21}}},{"uri":"$ROOT/Counters/src/report.swift","range":{"start":{"line":4,"character":41},"end":{"line":4,"character":46}}},{"uri":"$ROOT/Counters/tests/counter_test.swift","range":{"start":{"line":4,"character":8},"end":{"line":4,"character":13}}}]}
# from a use, without the declaration
-> {"method":"textDocument/references","params":{"textDocument":{"uri":"$ROOT/Counters/tests/counter_test.swift"},"position":{"line":4,"character":10},"context":{"includeDeclaration":false}}}
<- {"id":3,"result":[{"uri":"$ROOT/Counters/src/counter.swift","range":{"start":{"line":2,"character":34}}},{"uri":"$ROOT/Counters/src/report.swift","range":{"start":{"line":1,"character":16}}},{"uri":"$ROOT/Counters/src/report.swift","range":{"start":{"line":4,"character":41}}},{"uri":"$ROOT/Counters/tests/counter_test.swift","range":{"start":{"line":4,"character":8}}}]}
# a local: its references stay in its scope
-> {"method":"textDocument/references","params":{"textDocument":{"uri":"$ROOT/Counters/tests/counter_test.swift"},"position":{"line":2,"character":4},"context":{"includeDeclaration":true}}}
<- {"id":4,"result":[{"range":{"start":{"line":2,"character":4}}},{"range":{"start":{"line":3,"character":0}}},{"range":{"start":{"line":4,"character":6}}},{"range":{"start":{"line":4,"character":22}}}]}
-> {"method":"textDocument/prepareRename","params":{"textDocument":{"uri":"$ROOT/Counters/src/counter.swift"},"position":{"line":2,"character":36}}}
<- {"id":5,"result":{"start":{"line":2,"character":34},"end":{"line":2,"character":39}}}
-> {"method":"textDocument/rename","params":{"textDocument":{"uri":"$ROOT/Counters/src/counter.swift"},"position":{"line":2,"character":36},"newName":"value"}}
<- {"id":6,"result":{"changes":{"$ROOT/Counters/src/counter.swift":[{"range":{"start":{"line":1,"character":15}},"newText":"value"},{"range":{"start":{"line":2,"character":34}},"newText":"value"}],"$ROOT/Counters/src/report.swift":[{"newText":"value"},{"newText":"value"}],"$ROOT/Counters/tests/counter_test.swift":[{"newText":"value"}]}}}
# not a name, and not something the package declares (the standard library's `print`)
-> {"method":"textDocument/rename","params":{"textDocument":{"uri":"$ROOT/Counters/src/counter.swift"},"position":{"line":2,"character":36},"newName":"default"}}
<- {"id":7,"error":{"code":-32602}}
-> {"method":"textDocument/prepareRename","params":{"textDocument":{"uri":"$ROOT/Counters/tests/counter_test.swift"},"position":{"line":4,"character":2}}}
<- {"id":8,"result":null}
-> {"method":"shutdown"}
<- {"id":9,"result":null}
-> {"method":"exit"}
exit 0

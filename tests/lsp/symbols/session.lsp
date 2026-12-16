# the outline of a file that is not open is read from disk; positions are UTF-16 by default
# (the emoji before `b` is two UTF-16 code units)
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"positionEncoding":"utf-16"}}}
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/shapes.tswift"}}}
<- {"id":2,"result":[{"name":"a","kind":14,"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":12}},"selectionRange":{"start":{"line":0,"character":4},"end":{"line":0,"character":5}}},{"name":"b","kind":14,"range":{"start":{"line":0,"character":14},"end":{"line":0,"character":23}},"selectionRange":{"start":{"line":0,"character":18},"end":{"line":0,"character":19}}},{"name":"Point","kind":23,"detail":"Equatable","range":{"start":{"line":1,"character":0},"end":{"line":4,"character":1}},"selectionRange":{"start":{"line":1,"character":7},"end":{"line":1,"character":12}},"children":[{"name":"x","kind":8,"detail":"Int","selectionRange":{"start":{"line":2,"character":8}}},{"name":"move","kind":6,"detail":"(by d: Int)","range":{"start":{"line":3,"character":4},"end":{"line":3,"character":44}},"selectionRange":{"start":{"line":3,"character":18},"end":{"line":3,"character":22}}}]},{"name":"Shape","kind":10,"children":[{"name":"circle","kind":22,"detail":"(r: Double)","selectionRange":{"start":{"line":6,"character":9},"end":{"line":6,"character":15}}},{"name":"square","kind":22}]}]}
-> {"method":"shutdown"}
<- {"id":3,"result":null}
-> {"method":"exit"}
exit 0

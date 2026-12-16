# a client that accepts UTF-8 positions gets byte columns (the emoji is four bytes)
-> {"method":"initialize","params":{"capabilities":{"general":{"positionEncodings":["utf-8","utf-16"]}}}}
<- {"id":1,"result":{"capabilities":{"positionEncoding":"utf-8"}}}
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/shapes.tswift"}}}
<- {"id":2,"result":[{"name":"a","range":{"end":{"line":0,"character":14}}},{"name":"b","range":{"start":{"line":0,"character":16},"end":{"line":0,"character":25}},"selectionRange":{"start":{"line":0,"character":20},"end":{"line":0,"character":21}}},{"name":"Point"},{"name":"Shape"}]}
-> {"method":"shutdown"}
<- {"id":3,"result":null}
-> {"method":"exit"}
exit 0

# a request before `initialize`
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/none.tswift"}}}
<- {"id":1,"error":{"code":-32002}}
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":2,"result":{}}
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":3,"error":{"code":-32600}}
# an unknown request, an ignored notification, a cancellation
-> {"method":"workspace/symbol","params":{"query":"x"}}
<- {"id":4,"error":{"code":-32601}}
-> {"method":"$/cancelRequest","params":{"id":4}}
-> {"method":"$/setTrace","params":{"value":"off"}}
# a file that does not exist has no symbols
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/none.tswift"}}}
<- {"id":5,"result":null}
-> {"method":"shutdown"}
<- {"id":6,"result":null}
# requests after shutdown
-> {"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":"$ROOT/none.tswift"}}}
<- {"id":7,"error":{"code":-32600}}
-> {"method":"exit"}
exit 0

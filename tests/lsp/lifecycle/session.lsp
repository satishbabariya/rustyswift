# initialize, shutdown, exit: status 0
-> {"method":"initialize","params":{"rootUri":"$ROOT","capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"positionEncoding":"utf-16","textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":false}},"documentSymbolProvider":true},"serverInfo":{"name":"rustyswift"}}}
-> {"method":"initialized","params":{}}
-> {"method":"shutdown"}
<- {"id":2,"result":null}
-> {"method":"exit"}
exit 0

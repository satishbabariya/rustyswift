# formatting re-indents (and changes nothing else): one level per open bracket, `case` at the
# `switch`'s level, with the client's tab size
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"documentFormattingProvider":true}}}
-> {"method":"textDocument/formatting","params":{"textDocument":{"uri":"$ROOT/main.swift"},"options":{"tabSize":2,"insertSpaces":true}}}
<- {"id":2,"result":[{"range":{"start":{"line":1,"character":0},"end":{"line":1,"character":0}},"newText":"  "},{"range":{"start":{"line":3,"character":0},"end":{"line":3,"character":1}},"newText":"    "},{"range":{"start":{"line":4,"character":0},"end":{"line":4,"character":4}},"newText":"  "},{"range":{"start":{"line":5,"character":0},"end":{"line":5,"character":0}},"newText":"    "},{"range":{"start":{"line":6,"character":0},"end":{"line":6,"character":0}},"newText":"  "}]}
# tabs
-> {"method":"textDocument/formatting","params":{"textDocument":{"uri":"$ROOT/main.swift"},"options":{"tabSize":4,"insertSpaces":false}}}
<~ {"id":3,"result":[{"newText":"\t"}]}
-> {"method":"shutdown"}
<- {"id":4,"result":null}
-> {"method":"exit"}
exit 0

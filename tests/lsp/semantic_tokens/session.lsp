# semantic tokens, from the lexer and the parser: keyword, a declared variable, operator,
# number, comment; a function call, a string with an interpolation
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1,"result":{"capabilities":{"semanticTokensProvider":{"legend":{"tokenTypes":["namespace","type","class","enum","interface","struct","typeParameter","parameter","variable","property","enumMember","function","method","keyword","comment","string","number","operator"],"tokenModifiers":["declaration","static"]},"full":true}}}}
-> {"method":"textDocument/semanticTokens/full","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
<- {"id":2,"result":{"data":[0,0,3,13,0,0,4,1,8,1,0,2,1,17,0,0,2,1,16,0,0,2,4,14,0,1,0,5,11,0,0,6,5,15,0,0,5,1,8,0,0,1,2,15,0]}}
-> {"method":"shutdown"}
<- {"id":3,"result":null}
-> {"method":"exit"}
exit 0

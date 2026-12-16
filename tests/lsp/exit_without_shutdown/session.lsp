# `exit` without `shutdown` ends the server with status 1
-> {"method":"initialize","params":{"capabilities":{}}}
<- {"id":1}
-> {"method":"exit"}
exit 1

// Two statements or declarations on one line: reported where the `;` goes, the end of the
// first, as Swift reports it.
// error: consecutive_statements_position.swift:7:10
// error: consecutive_statements_position.swift:8:21
// error: consecutive statements on a line must be separated by `;`
let a = 1
let b = 2 print(a)
struct S { var x = 1 var y = 2 }

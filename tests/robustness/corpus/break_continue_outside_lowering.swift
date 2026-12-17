// break_continue_outside.swift with every line that has a syntax error removed, so the rest reaches the lowering
break
continue
func f() { break }
outer: for i in [1] { continue inner }
return 5

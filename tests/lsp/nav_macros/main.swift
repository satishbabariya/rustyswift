let count = 3
let v = #vec(count, 20)
#println("{} {}", count, #line)
#assert_eq(v.count, 2)

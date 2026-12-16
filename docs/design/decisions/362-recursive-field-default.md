# 362: a field default that needs itself again is an error

A stored-property default (`let s = …`) is inlined at each memberwise construction that omits the
field. When the default constructs its own struct without that field, the inlining never
terminates. `struct V { let s = V(a: 1)...V(a: 2) }` doubles the work at every level. The expression
depth guard bounds only the depth, so tswiftc ran out of memory instead of reporting an error.
tswift-fuzz found this case.

`Lcx::inlining_defaults` holds the (struct, field) defaults being inlined. `memberwise` reports
re-entry into the same pair at the default's span ("the default value of `V.s` constructs `V`
without `s:`, which needs this default again") and returns an error expression. A default that
passes the field explicitly (`var children: [Node] = [Node(value: 0, children: [])]`) is not
re-entry and still works.

Deviation: Swift accepts a default that reaches itself only conditionally, for example
`var kids: [V] = flag ? [V()] : []`, and evaluates it at run time. tswift rejects it at compile
time. Before this change it exhausted memory. An unconditional self-reference would recurse
forever at run time in Swift too.

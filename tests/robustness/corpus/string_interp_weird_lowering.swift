// string_interp_weird.swift with every line that has a syntax error removed, so the rest reaches the lowering
let x = 1
print("\(x)\(x)\(x)")
print("\("nested \("deeper \(x)")")")
print(#"raw \#(x) \(x)"#)
print("""
    multi \(x)
      indented
    """)
print("""
    """)

// multiline_edge.swift with every line that has a syntax error removed, so the rest reaches the lowering
let a = """
"""
let b = """
    \
    continued
    """
let c = #"""
    raw """ inside
    """#
print(a, b, c)

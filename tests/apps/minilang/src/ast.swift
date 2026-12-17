indirect enum Expr {
    case number(Double)
    case string(String)
    case bool(Bool)
    case nilValue
    case variable(String, line: Int)
    case list([Expr])
    case unary(String, Expr, line: Int)
    case binary(String, Expr, Expr, line: Int)
    case call(Expr, [Expr], line: Int)
    case index(Expr, Expr, line: Int)
    case lambda([String], [Stmt])
}

indirect enum Stmt {
    case letDecl(String, Expr)
    case assign(String, Expr, line: Int)
    case setIndex(Expr, Expr, Expr, line: Int)
    case expr(Expr)
    case ifElse(Expr, [Stmt], [Stmt])
    case whileLoop(Expr, [Stmt])
    case function(String, [String], [Stmt])
    case returnStmt(Expr)
}

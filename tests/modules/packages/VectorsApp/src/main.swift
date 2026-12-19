import /* the library */	Vectors
let a = Vec2(1, 2), b = Vec2(3, 4)
print(a <+> b, a <+> b ** 2)
print(a • b + 1, [a, b].reduce(Vec2(0, 0), <+>))

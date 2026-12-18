protocol Named {}
extension Named { func kind() -> String { "\(type(of: self))" } }
struct Box<T>: Named { var v: T }
struct Field: Named {}
struct Vec: Named {}
extension Int: Named {}
print(Box(v: 1).kind())
print(Box(v: Optional(2)).kind())
print(Box(v: UInt64(3)).kind())
print(Box(v: UInt(3)).kind())
print(Field().kind(), Vec().kind())
print(type(of: Box(v: 1)), type(of: Field()))
print(type(of: Optional(2)))

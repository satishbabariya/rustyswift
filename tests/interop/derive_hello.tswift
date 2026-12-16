// A dependency-free proc-macro derive (derive_hello/lib.rs) on a struct, an enum and a type
// declared inside a function.
import derive_hello

@derive(HelloMacro)
struct Point {
    var x: Int
    var y: Int
}

@derive(HelloMacro)
enum Shape {
    case circle(Double)
    case square
}

print(Point.hello_macro())
print(Point.field_names())
print(Shape.hello_macro())
print(Shape.field_names())

func demo() {
    @derive(HelloMacro)
    struct Local {
        var name: String
    }
    print(Local.hello_macro())
}
demo()

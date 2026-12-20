// error: type `Color` has no member `purple`
// not-error: in this crate
enum Color { case red, green }
let c: Color = .purple

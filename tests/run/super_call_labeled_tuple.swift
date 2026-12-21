// `super.m()` has the superclass method's type: its labeled tuple's fields by name
class View {
    func size() -> (w: Int, h: Int) { (1, 2) }
    var insets: (top: Int, left: Int) { (3, 4) }
}
class Label: View {
    override func size() -> (w: Int, h: Int) {
        let s = super.size()
        return (s.w + 2, s.h + 1)
    }
    override var insets: (top: Int, left: Int) {
        let i = super.insets
        return (i.top * 10, i.left * 10)
    }
}
let l = Label()
print(l.size(), l.size().w, l.insets.left)

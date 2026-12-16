import Graphics

// A library's nested types, named as `Outer.Inner` and `Lib.Outer.Inner` (#295).
var c = Canvas()
let p = Canvas.Pixel(x: 1, y: 2)
c.add(p.moved(by: 1))
let q: Graphics.Canvas.Pixel = Graphics.Canvas.Pixel(x: 5, y: 5)
c.add(q)
let m: Canvas.Mode = .stroke
c.mode = m
for px in c.pixels {
    print(describe(px))
}
switch c.mode {
case .fill: print("fill")
case .stroke: print("stroke")
}
let brush = Canvas.Brush(width: 3)
print(brush.width)
var b = Box<Int>()
b.put(7)
b.slots.append(Box<Int>.Slot(value: 8))
let slot: Box<Int>.Slot = b.slots[1]
print(b.slots[0].value + slot.value)
print(p)
print(b.total())
var words = Box<String>()
words.put("ab")
words.put("cd")
print(words.joined())

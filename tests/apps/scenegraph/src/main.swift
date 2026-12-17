func buildScene() -> Group {
    let root = Group(name: "root")
    root.add(Box(name: "sky", at: Point(x: 0, y: 0), size: Size(width: 24, height: 4), fill: .blue))
    root.add(Box(name: "ground", at: Point(x: 0, y: 8), size: Size(width: 24, height: 2), fill: .green))

    let house = Group(name: "house", offset: Point(x: 3, y: 4))
    house.add(Box(name: "walls", at: Point(x: 0, y: 1), size: Size(width: 6, height: 3), fill: .red))
    house.add(Wedge(name: "roof", at: Point(x: 0, y: -2), legX: 6, legY: 3, fill: .black))
    house.add(Box(name: "door", at: Point(x: 2, y: 2), size: Size(width: 2, height: 2), fill: .yellow))
    root.add(house)

    let sun = Circle(name: "sun", center: Point(x: 18, y: 3), radius: 2.5, fill: .yellow)
    root.add(sun)
    return root
}

func section(_ title: String) {
    print("== \(title) ==")
}

let scene = buildScene()

section("outline")
let outline = OutlinePrinter()
scene.accept(outline, origin: .zero)
for line in outline.lines { print(line) }

section("bounds")
print("scene:", scene.bounds)
if let house = scene.find("house") {
    print("house:", house.bounds)
    print(house)
}
if let door = scene.find("door") as? Box {
    print("door size \(format(door.size.width))x\(format(door.size.height)), area \(format(door.area))")
}
print("missing:", scene.find("moon") == nil ? "none" : "found")

section("areas")
let counter = AreaCounter()
scene.accept(counter, origin: .zero)
print("shapes:", counter.shapes)
for line in counter.report { print(line) }

section("render")
let raster = Rasterizer(width: 24, height: 10)
scene.accept(raster, origin: .zero)
print(raster.render())
let painted = Color.allCases.map { "\($0.rawValue)=\(raster.count(of: $0))" }
print(painted.joined(separator: " "))

section("hit testing")
for p in [Point(x: 18, y: 3), Point(x: 5.5, y: 7.5), Point(x: 4.5, y: 5.2), Point(x: 1, y: 1), Point(x: 30, y: 30)] {
    let tester = HitTester(target: p)
    scene.accept(tester, origin: .zero)
    print("\(p) -> \(tester.hit ?? "nothing")")
}

section("edit")
if let sun = scene.find("sun") {
    sun.isVisible = false
}
scene.remove(named: "ground")
if let house = scene.find("house") {
    house.offset = house.offset + Point(x: 10, y: 0)
}
print("scene:", scene.bounds)
let after = Rasterizer(width: 24, height: 10)
scene.accept(after, origin: .zero)
print(after.render())
let shapes: [Node] = [Box(name: "a", at: .zero, size: Size(width: 2, height: 3), fill: .red),
                      Circle(name: "b", center: .zero, radius: 1, fill: .blue),
                      Group(name: "c")]
for node in shapes {
    switch node {
    case let box as Box: print("box with area", format(box.area))
    case let circle as Circle: print("circle with radius", format(circle.radius))
    default: print("other:", node)
    }
}

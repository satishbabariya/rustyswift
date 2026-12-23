# Classes

A class is a reference type. Several references can point to the same object, a change made
through one of them is seen through all of them, and the object is freed (its `deinit` runs)
when the last strong reference goes away. RustySwift classes follow Swift's model, with three
differences that come from the Rust core: a reference held in a variable *moves* like any other
non-`Copyable` value (`copy` makes a second reference), a class object cannot cross threads, and
class inheritance is still being completed (see [Inheritance](#inheritance)).

The design, with the reasons for each decision, is in
[docs/design/classes.md](../../design/classes.md).

## Declaring a class

A class has stored properties (`let` and `var`), initializers, methods, computed properties
and static members. `class` and `final class` mean the same thing: every class is final.

```swift
final class Counter {
    let name: String
    var count = 0

    init(name: String) {
        self.name = name
    }

    func increment(by amount: Int = 1) {
        count += amount
    }

    var isZero: Bool { count == 0 }
}

let c = Counter(name: "clicks")
c.increment()
c.increment(by: 4)
print(c.name, c.count, c.isZero)
```

```output
clicks 5 false
```

Methods are never `mutating`: a method changes the object, not the reference, so `c` can be a
`let`. A `let` property cannot be changed after initialization.

## Initializers

A designated initializer sets every stored property that has no default value, then may use
`self` (Swift's two-phase initialization). A `convenience` initializer delegates to another
initializer with `self.init(...)`. Initializers can be failable (`init?`) and can throw.

```swift
final class Account: CustomStringConvertible {
    let owner: String
    var balance: Int
    var history: [Int] = []

    init(owner: String, balance: Int) {
        self.owner = owner
        self.balance = balance
        record(balance)
    }

    convenience init(owner: String) {
        self.init(owner: owner, balance: 0)
    }

    init?(code: String) {
        guard !code.isEmpty else { return nil }
        self.owner = code
        self.balance = 100
    }

    func record(_ amount: Int) {
        history.append(amount)
    }

    var description: String { "\(owner): \(balance)" }
}

let a = Account(owner: "ann", balance: 10)
let b = Account(owner: "bob")
print(a, b, a.history)
print(Account(code: "") == nil, Account(code: "x")!)
```

```output
ann: 10 bob: 0 [10]
true x: 100
```

A class whose stored properties all have default values gets an `init()`. A class with a
stored property that has neither a default value nor an initializer is an error:

```swift,fail
final class User {
    let name: String
}
```

```error
class 'User' has no initializers
```

## References, `copy` and identity

Assigning a class reference, or passing it to a consuming position, moves the reference at its
last use, and makes a second reference to the *same* object when the variable is used again (an
`Rc` clone: the object is not copied). `copy a` makes that second reference explicitly. `===` and
`!==` compare identity.

```swift
final class Box {
    var value = 0
}

let a = Box()
let b = copy a
b.value = 42
print(a.value, a === b)
let c = Box()
print(a !== c, ObjectIdentifier(a) == ObjectIdentifier(b))
```

```output
42 true
true true
```

`let b = a` with `a` used afterwards is the same second reference:

```swift
final class Box {
    var value = 0
}

let a = Box()
let b = a
b.value = 1
print(a.value)
```

```output
1
```

With `--no-implicit-copies`, using a reference after it moved is an error, with `copy` as the
fix:

```swift,fail,explicit
final class Box {
    var value = 0
}

let a = Box()
let b = a
b.value = 1
print(a.value)
```

```error
a class reference is not `Copyable`: assigning or passing it moves it
let b = copy a
```

Passing a reference to a function that keeps it moves it too; a function that only uses it
borrows it, as does a `borrowing` parameter. Reading a property copies its value out.

```swift
final class Box {
    var value = 0
}

func bump(_ b: borrowing Box) {
    b.value += 1
}

func keep(_ b: Box) -> Box {
    b
}

let a = Box()
bump(a)
bump(a)
let k = keep(copy a)
print(a.value, k === a)
```

```output
2 true
```

## Equality and hashing

As in Swift, a class gets no synthesized `==` or `hash(into:)`: an `Equatable` class declares
`static func ==` (or a global `func ==` on two of its values), and a `Hashable` class also
declares `hash(into:)`. Then `==`, `!=`, `contains`, `Set` and `Dictionary` keys work on its
references. In a hierarchy, a base's `==` and `hash(into:)` serve its subclasses, and an
overriding `hash(into:)` is dispatched.

```swift
final class Point: Hashable {
    let x: Int
    let y: Int
    init(x: Int, y: Int) {
        self.x = x
        self.y = y
    }
    static func == (lhs: Point, rhs: Point) -> Bool { lhs.x == rhs.x && lhs.y == rhs.y }
    func hash(into hasher: inout Hasher) {
        hasher.combine(x)
        hasher.combine(y)
    }
}

let a = Point(x: 1, y: 2)
let b = Point(x: 1, y: 2)
print(a == b, a === b)
let seen: Set<Point> = [copy a, copy b, Point(x: 0, y: 0)]
print(seen.count, seen.contains(Point(x: 0, y: 0)))
```

```output
true false
2 true
```

A `Comparable` class declares `static func <` (or a global `func <` on two of its values) next to
its `==`. Then `<`, `>`, `<=`, `>=`, `sort()`, `sorted()`, `min()` and `max()` work on its
references. In a hierarchy, a base's `<` orders its subclasses' values. Two values of different
classes compare as their nearest common superclass, as for `==`.

```swift
class Task: Comparable {
    let priority: Int
    init(priority: Int) { self.priority = priority }
    static func == (lhs: Task, rhs: Task) -> Bool { lhs.priority == rhs.priority }
    static func < (lhs: Task, rhs: Task) -> Bool { lhs.priority < rhs.priority }
}
final class Chore: Task {}

let tasks: [Task] = [Chore(priority: 3), Task(priority: 1), Chore(priority: 2)]
print(tasks.sorted().map { $0.priority }, Task(priority: 5) > Chore(priority: 4))
```

```output
[1, 2, 3] true
```

## Operators

A class can declare the other operator functions too: `+`, `*`, prefix `-`, `+=`, and a `<`
outside `Comparable`, in the class or at the top level, with operands of other types as well
(`static func * (v: Vec, k: Double)`). As in Swift, an operator of a superclass applies to its
subclasses' values, and an operator can be passed as a function value
(`sorted(by: <)`, `reduce(zero, +)`).

```swift
final class Money {
    let cents: Int
    init(cents: Int) { self.cents = cents }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func * (a: Money, k: Int) -> Money { Money(cents: a.cents * k) }
    static func += (a: inout Money, b: Money) { a = a + b }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }
}

var total = Money(cents: 250) * 2
total += Money(cents: 99)
let wallet = [Money(cents: 5), Money(cents: 1)]
print(total.cents, wallet.sorted(by: <).map { $0.cents }, wallet.reduce(Money(cents: 0), +).cents)
```

```output
599 [1, 5] 6
```

A compound assignment to a class value stored in a class's property (`wallet.total += m`) reads
the property, applies the operator, and stores the result back, as Swift does. A `==` or `<`
(of a `Comparable` class) between a class and another type is an error for now. A library's
public operators work on its classes in a client, as its `==` does.

## Printing

A class prints as `module.Name`, as in Swift: in `shapes.swift`, `print(Circle())` prints
`shapes.Circle`, and a generic class adds its type arguments (`shapes.Box<Swift.Int>`). The
module is the file name, or `main` when the file name is not an identifier. A class that
conforms to `CustomStringConvertible` prints its `description`:

```swift
final class Temperature: CustomStringConvertible {
    var celsius: Double
    init(celsius: Double) { self.celsius = celsius }
    var description: String { "\(celsius)°C" }
}

let t = Temperature(celsius: 21.5)
print(t, "now \(t)")
```

```output
21.5°C now 21.5°C
```

## `deinit`

`deinit` runs when the last strong reference goes away. Its body can read the properties.

```swift
final class File {
    let path: String
    init(path: String) { self.path = path }
    deinit { print("closing \(path)") }
}

func work() {
    let f = File(path: "a.txt")
    print("using \(f.path)")
}

work()
print("done")
```

```output
using a.txt
closing a.txt
done
```

## `weak` and `unowned`

A cycle of strong references is never freed, as in Swift. Break it with a `weak` reference
(an optional that becomes `nil` when the object is freed) or an `unowned` one (not optional;
using it after the object is freed traps).

```swift
final class Node {
    let id: Int
    weak var parent: Node?
    var children: [Node] = []

    init(id: Int) { self.id = id }

    func add(_ child: Node) {
        child.parent = self
        children.append(child)
    }

    deinit { print("free \(id)") }
}

func build() {
    let root = Node(id: 1)
    root.add(Node(id: 2))
    print(root.children[0].parent?.id ?? 0)
}

build()
```

```output
1
free 1
free 2
```

`unowned(unsafe)` is accepted and means `unowned`: RustySwift always checks.

## Closures and capture lists

A closure that uses `self` inside a class captures a strong reference to the object. Use a
capture list to capture it weakly (`[weak self]`, then `guard let self`) or unowned
(`[unowned self]`). Capture lists also work for other references: `[weak node]` (then
`guard let node` makes `node` a strong reference again), and `[x]` captures a copy of `x` when
the closure is created.

```swift
final class Timer {
    var ticks = 0
    var onTick: (() -> Void)? = nil

    init() {
        onTick = { [weak self] in
            guard let self else { return }
            self.ticks += 1
        }
    }

    func fire() {
        if let f = onTick { f() }
    }

    deinit { print("timer freed") }
}

func run() {
    let t = Timer()
    t.fire()
    t.fire()
    print(t.ticks)
}

run()
```

```output
2
timer freed
```

With a strong capture (`onTick = { self.ticks += 1 }`) the timer and its closure would keep
each other alive, and `deinit` would never run.

## Protocols and class existentials

A class conforms to protocols as a struct does, and a generic function constrained by a protocol
accepts a class. A protocol that inherits `AnyObject` can only be adopted by classes; `any P` of
such a protocol is a reference to an object of any conforming class. It can be stored in arrays,
held `weak`, compared with `===`, and cast back to its class. Protocol extensions take the place
of a base class's shared methods.

```swift
protocol Shape: AnyObject {
    var name: String { get }
    func area() -> Double
}

extension Shape {
    func describe() -> String { "\(name): \(area())" }
}

final class Square: Shape {
    let name = "square"
    var side: Double
    init(side: Double) { self.side = side }
    func area() -> Double { side * side }
}

final class Circle: Shape {
    let name = "circle"
    let radius: Double
    init(radius: Double) { self.radius = radius }
    func area() -> Double { 3.0 * radius * radius }
}

func largest<T: Shape>(_ a: borrowing T, _ b: borrowing T) -> Double {
    max(a.area(), b.area())
}

let square = Square(side: 2.0)
let shapes: [any Shape] = [copy square, Circle(radius: 1.0)]
square.side = 3.0
print(shapes.map { $0.describe() })
print(shapes[0] === square, largest(square, Square(side: 1.0)))
```

```output
["square: 9.0", "circle: 3.0"]
true 9.0
```

A class-constrained protocol's requirement can take or return `Self`. As in Swift, a non-final
class meets it with a method that takes the class itself and returns `Self`, a subclass can
override that method, and the result has the type of the object it is called on. Generic code
gets its own type back, and so does a call on `any P` for a requirement returning `Self`.

```swift
protocol Linked: AnyObject {
    var name: String { get }
    func joined(_ other: Self) -> Self
    func copy() -> Self
}

class Node: Linked {
    let name: String
    required init(_ name: String) { self.name = name }
    func joined(_ other: Node) -> Self { Self(name + other.name) }
    func copy() -> Self { Self(name) }
}

final class Leaf: Node {
    override func copy() -> Self { Self(name + "2") }
    func shout() -> String { name.uppercased() }
}

func pair<T: Linked>(_ a: T, _ b: T) -> T { a.joined(b).copy() }

let leaf = Leaf("b")
print(pair(Node("a"), Node("b")).name, pair(leaf, leaf).shout())
print(leaf.joined(Node("c")).shout())
let all: [any Linked] = [Node("x"), leaf]
print(all.map { $0.copy().name })
```

```output
ab BB2
BC
["x", "b2"]
```

`[AnyObject]` holds references to objects of any class. An Array of a class converts to an
Array of `AnyObject` or of a class-constrained protocol, as it converts to an Array of a
superclass: the new Array holds the same objects.

```swift
protocol Shape: AnyObject { func area() -> Double }
final class Square: Shape {
    let side: Double
    init(side: Double) { self.side = side }
    func area() -> Double { side * side }
}

let squares = [Square(side: 2), Square(side: 3)]
let shapes: [any Shape] = squares
var objects: [AnyObject] = squares
objects += shapes as [AnyObject]
print(shapes.map { $0.area() }, objects.count, objects[0] === squares[0])
```

```output
[4.0, 9.0] 4 true
```

## Casts

`as?`, `as!` and `is` convert a class existential (or `AnyObject`) back to a class: a class object
knows its class at run time. `as?` gives `nil` and `as!` traps when the object is of another class.
They also work from an `any P` of any protocol to a class: an `any P` that holds a value of a
struct or an enum is not of that class.

```swift
protocol Animal: AnyObject {
    func speak() -> String
}

final class Dog: Animal {
    var tricks = 0
    init() {}
    func speak() -> String { "woof" }
}

final class Cat: Animal {
    init() {}
    func speak() -> String { "meow" }
}

let pets: [any Animal] = [Dog(), Cat()]
for pet in borrow pets {
    if let dog = pet as? Dog {
        dog.tricks += 1
        print("a dog with \(dog.tricks) trick")
    }
    print(pet is Cat, pet.speak())
}
```

```output
a dog with 1 trick
false woof
true meow
```

A `switch` over a class value can use `as` and `is` patterns, with `where` clauses, as in Swift.
It runs as the chain of `if let x = node as? Box` / `node is Group` tests the cases spell, in
order, and `default` (or `_`) runs when none matches:

```swift
class Node {}
final class Box: Node {
    let side: Int
    init(side: Int) { self.side = side }
}
final class Circle: Node {}
final class Group: Node {}

func describe(_ node: Node) -> String {
    switch node {
    case let box as Box where box.side > 9:
        return "big box"
    case let box as Box:
        return "box \(box.side)"
    case is Circle, is Group:
        return "round or grouped"
    default:
        return "node"
    }
}

let nodes: [Node] = [Box(side: 12), Box(side: 2), Group(), Node()]
for n in borrow nodes {
    print(describe(copy n))
}
```

```output
big box
box 2
round or grouped
node
```

The value switched over must be a name or a property (`switch node`, `switch self.root`; bind an
expression with `let` first), and `as`/`is` cases cannot be mixed with other patterns in one
`switch`.

Values that are not class references have no run-time type information, so `is`, `as?` and `as!`
on them are errors.

## Exclusivity

Each `var` property is its own exclusivity domain, checked at run time as in Swift: modifying
a property (`+=`, a `mutating` call, an `inout` argument) while the same property is already
being modified traps, with the property's name in the message.

```swift,trap
final class Counter {
    var value = 0
}

func addTwice(_ n: inout Int, _ c: borrowing Counter) {
    n += 1
    c.value += 1
}

let c = Counter()
addTwice(&c.value, c)
```

```trap
Simultaneous accesses to Counter.value
```

Accesses to *different* properties of one object never conflict.

## Properties of Rust types

Reading a stored property gives a copy, as in Swift. When a Rust method is called on a property
whose type is a Rust type, the method instead runs on the property itself. This lets a class hold
values that cannot be copied, such as a channel's `Receiver`, a `JoinHandle` or a `File`:

- On a `let` property, the method borrows the value in place.
- On a `var` property, the method runs inside one modify access. This is the same access as a
  `mutating` call, so `queue.push_back(x)` changes the property and not a copy.
- A method that returns a borrow into the value (`get`, `front`, `iter`, `keys`, …) still runs
  on a copy of a `var` property, because the borrow cannot outlive the access.
- A method that consumes the value (`into_…`) runs on a copy.

```swift
final class Inbox {
    let rx: std.sync.mpsc.Receiver<Int>
    var log = std.collections.VecDeque<Int>.new()
    init(rx: std.sync.mpsc.Receiver<Int>) { self.rx = rx }
    func drain() {
        while let n = rx.try_recv().ok() {
            log.push_back(n)
        }
    }
}
let (tx, rx) = std.sync.mpsc.channel<Int>()
tx.send(1).unwrap()
tx.send(2).unwrap()
let inbox = Inbox(rx: rx)
inbox.drain()
print(inbox.log.len(), inbox.log.front())
```

```output
2 Optional(1)
```

## Inheritance

Swift's guidance applies: share behavior with protocols (and protocol extensions) and
composition first. When a design does call for a class hierarchy, or when you port Swift code
that has one, RustySwift supports single inheritance: a superclass, `override`, `super`, upcasts and
dynamic dispatch, with Swift's rules.

```swift
class Animal {
    let name: String
    var legs = 4
    init(name: String) {
        self.name = name
    }
    func speak() -> String { "..." }
    func intro() -> String { "\(name) says \(speak())" }
}

class Dog: Animal {
    var tricks = 0
    override init(name: String) {
        tricks = 1
        super.init(name: name)
    }
    override func speak() -> String { "woof (\(tricks) tricks)" }
}

final class Puppy: Dog {
    override func speak() -> String { "yip, then " + super.speak() }
    init() {
        super.init(name: "bit")
        legs = 4
    }
}

let pets: [Animal] = [Animal(name: "generic"), Dog(name: "rex"), Puppy()]
for p in pets {
    print(p.intro())
}
```

```output
generic says ...
rex says woof (1 tricks)
bit says yip, then woof (1 tricks)
```

- A method call dispatches to the override of the object's class, also from the superclass's
  own methods (`intro` calls `speak`) and from its `init` after `super.init`.
- A designated `init` sets the class's own stored properties, then calls `super.init(…)`; after
  that it can use `self` and the inherited properties (Swift's two-phase initialization). When
  the superclass has a designated `init()`, the call is implicit at the end of the `init`.
- Initializers are inherited by Swift's rules: a subclass that declares no designated `init` (and
  gives its new stored properties initial values) inherits the superclass's designated inits, and
  a subclass that has all of them, declared or inherited, also inherits its `convenience` inits. A
  `required init` must be provided by every subclass, marked `required`.
- A subclass value converts to its superclass type where one is expected: an annotated `let`, an
  argument, an element of `[Animal]`. Without an annotation, `[Dog(…), Cat(…)]` is an
  `[Animal]` (the nearest common superclass).
- `as?`, `as!` and `is` cast to any class of the hierarchy, from a superclass, `AnyObject` or
  another class type. A cast that always succeeds gets Swift's warning.
- A `deinit` runs the subclass's body, then the superclass's, up to the root.

Properties and subscripts are overridden like methods. A subclass can override a computed
property, a subscript, or a stored property, either with observers or with a computed getter and
setter. `super.p` and `super[i]` read and write the superclass's version:

```swift
class Thermostat {
    var target = 20
    var display: String { "\(target)°" }
    init() {}
    func warmer() { target += 1 }
}

class LoggingThermostat: Thermostat {
    override var target: Int {
        didSet { print("target: \(oldValue) -> \(target)") }
    }
    override var display: String { "[" + super.display + "]" }
}

let t: Thermostat = LoggingThermostat()
t.warmer()
print(t.display)
```

```output
target: 20 -> 21
[21°]
```

- The class that declares a stored property sets it directly in its own designated
  initializers: a subclass's observers do not run there, as in Swift.
- Static members are inherited: `LoggingThermostat.make()` calls `Thermostat`'s
  `static func make()`. `class func` and `class var` members can be overridden: see
  [Type members and metatypes](#type-members-and-metatypes).
- Changing part of an overridden property in place (`items.append(x)`, `items[i] = v`) goes
  through its getter and setter, so the overriding observers run, as in Swift.

Conformances are inherited. A protocol adopted by a superclass is adopted by every subclass, and
a requirement met by an overridable method dispatches to the override. A generic parameter can be
constrained to a class with subclasses (`T: Animal`), and `print` shows the object's dynamic
class, or its `description`:

```swift
protocol Shape {
    func area() -> Double
}

class Polygon: Shape, CustomStringConvertible {
    let sides: Int
    init(sides: Int) { self.sides = sides }
    func area() -> Double { 0 }
    var description: String { "\(sides)-gon" }
}

class Square: Polygon {
    let side: Double
    init(side: Double) {
        self.side = side
        super.init(sides: 4)
    }
    override func area() -> Double { side * side }
}

func total<T: Polygon>(_ xs: [T]) -> Double { xs.map { $0.area() }.reduce(0, +) }

let shapes: [any Shape] = [Polygon(sides: 3), Square(side: 2)]
for s in borrow shapes {
    print(s.area())
}
let polys: [Polygon] = [Square(side: 1), Polygon(sides: 5)]
print(total(copy polys), polys[0], polys[0] is Square)
```

```output
0.0
4.0
1.0 4-gon true
```

A generic class can be a superclass or a subclass. A subclass names its superclass's type
arguments (`IntBox: Box<Int>`) or passes on its own (`Sub<T>: Box<T>`), and the inherited
members have the subclass's types:

```swift
class Box<T> {
    var value: T
    init(value: T) { self.value = value }
    func get() -> T { value }
}

class IntBox: Box<Int> {
    init() { super.init(value: 1) }
    override func get() -> Int { value * 10 }
}

class Tagged<T>: Box<T> {
    let tag: String
    init(value: T, tag: String) {
        self.tag = tag
        super.init(value: value)
    }
}

let boxes: [Box<Int>] = [IntBox(), Tagged(value: 2, tag: "t"), Box(value: 3)]
print(boxes.map { $0.get() })
let ib = IntBox()
print(ib.value + 1, Tagged(value: "s", tag: "t").get(), ib.get())
```

```output
[10, 2, 3]
2 s 10
```

### Type members and metatypes

A `class func` or a computed `class var` can be overridden in a subclass with `override class`,
and `super.m()` in the override calls the superclass's. The call goes to the class it is made
on, also when it is made inside an inherited type member: `Self.m()`, `self.m()` and a bare `m()`
in a `class func` or `static func` call the override of the class the member was called on, as
in Swift. A metatype value (`Shape.Type`, `Triangle.self`, `type(of: shape)`) dispatches the
same way, and constructs an object through a `required init`:

```swift
class Shape {
    required init() {}
    class var sides: Int { 0 }
    class func name() -> String { "shape" }
    class func describe() -> String { "\(name()) with \(sides) sides" }
}

class Triangle: Shape {
    override class var sides: Int { 3 }
    override class func name() -> String { "triangle" }
}

final class RightTriangle: Triangle {
    override class func name() -> String { "right " + super.name() }
}

print(RightTriangle.describe())
let shapes: [Shape] = [Shape(), Triangle(), RightTriangle()]
for s in shapes {
    print(type(of: s), type(of: s).sides)
}
let kind: Shape.Type = Triangle.self
let made = kind.init()
print(type(of: made), kind.describe())
```

```output
right triangle with 3 sides
Shape 0
Triangle 3
RightTriangle 3
Triangle triangle with 3 sides
```

- `Self.m()` in an instance method, and `type(of: obj).m()`, call the object's class's `m`.
  `Self()` and `self.init()` in a class method construct the class it was called on.
- A `class var` with a setter can be overridden with one; `Triangle.count = 3`, `t.count += 1`
  and a bare `count = 3` in a type member call the setter of the class named.
- `static` members are `final`, and so are `final class` ones, as in Swift: overriding one is an
  error (`cannot override static method`, `class method overrides a 'final' class method`).
  `override static func` overrides a `class func` and is final from there on.
- Metatypes are values: a `Shape.Type` can be stored, passed, returned, put in an Array or a
  Dictionary, compared with `==` and printed. `Triangle.self` converts to `Shape.Type` where
  that type is expected, and `c ? Triangle.self : RightTriangle.self` is a `Triangle.Type`.
- Constructing through a metatype needs a `required init`, as in Swift. A failable one gives an
  optional (`t.init(size: 3)?.area()`), a throwing one needs `try`, and an `async` one `await`.
- A type member declared in an extension of the class cannot be overridden, as in Swift, but
  `Self` in it is the class it was called on, so it calls the overrides of the others.
- An `async` `class func` can be overridden like any other.
- A closure over metatypes needs no annotation: `types.map { $0.init() }`.

```swift
class Loader {
    let name: String
    required init?(name: String) {
        if name.isEmpty { return nil }
        self.name = name
    }
    required init(remote: String) async { name = "remote " + remote }
    class func kind() -> String { "loader" }
    class func warmUp() async -> String { "warm " + kind() }
}

extension Loader {
    class func banner() -> String { "<\(kind())>" }
}

final class Cache: Loader {
    override class func kind() -> String { "cache" }
    override class func warmUp() async -> String { "cache then " + (await super.warmUp()) }
}

let kinds: [Loader.Type] = [Loader.self, Cache.self]
print(kinds.map { $0.banner() }, kinds.map { $0.init(name: "")?.name ?? "nil" })
for k in kinds {
    let l = await k.init(remote: "db")
    print(type(of: l), l.name, await k.warmUp())
}
```

```output
["<loader>", "<cache>"] ["nil", "nil"]
Loader remote db warm loader
Cache remote db cache then warm cache
```
- An `open class func` or `open class var` of a library can be overridden by another module's
  subclass, and the library's code that calls it through `Self` or a metatype calls the
  override.

These are errors or differ for now:
- overriding a generic `class func`, or an `async` one with an `inout` parameter, and overriding
  a `class` member in a hierarchy of generic classes, are errors (calling them works,
  statically);
- constructing through a metatype with a generic `required init` is an error (calling it on a
  class works).

### `Self` results

A method or type member that returns `Self` (or `Self?`) returns an object of the class it is
called on, as in Swift. A call on a subclass has the subclass's type, so a fluent chain keeps
it, and a `class func` that returns `Self` makes the class it is called on:

```swift
class Request {
    var headers: [String] = []
    required init() {}
    class func make() -> Self { Self() }
    func header(_ h: String) -> Self {
        headers.append(h)
        return self
    }
    func validated() -> Self? { headers.isEmpty ? nil : self }
}

final class Upload: Request {
    var bytes = 0
    func size(_ n: Int) -> Self {
        bytes = n
        return self
    }
}

let u: Upload = Upload.make().header("A").size(42).header("B")
print(u.headers, u.bytes, u.validated()?.bytes ?? 0)
```

```output
["A", "B"] 42 42
```

As in Swift, `Self` is the whole result or `Self?`; inside another type (`-> [Self]`) it is an
error, `covariant 'Self' or 'Self?' can only appear at the top level of method result type`.
A protocol extension's method returning `Self`, `Self?` or `[Self]` returns the class's
reference too.

A class meets a protocol *requirement* that returns `Self` (`func copied() -> Self`,
`static func make() -> Self`) and an initializer requirement (`init(seed:)`) as in Swift, and
is used through a generic `T: P` (`x.copied()`, `T.make()`, `T(seed: 1)`, `T.init(seed: 1)`)
or an `any P`, where the requirement's result is an `any P`. A subclass inherits the
conformance: a call through `T` or `any P` gives an object of the dynamic class.

```swift
protocol Copying {
    init(seed: Int)
    var seed: Int { get }
    func copied() -> Self
}

class Doc: Copying {
    let seed: Int
    required init(seed: Int) { self.seed = seed }
    func copied() -> Self { Self(seed: seed + 1) }
}
final class Memo: Doc {}

func twice<T: Copying>(_ x: T) -> T { x.copied().copied() }
func blank<T: Copying>(_ t: T.Type) -> T { T(seed: 0) }

let m: Memo = twice(Memo(seed: 1))
let d: Doc = Memo(seed: 7)
print(m.seed, blank(Memo.self).seed, twice(d) is Memo, twice(d).seed)
```

```output
3 0 true 9
```

Swift's rules for a class that may have subclasses apply: its method meeting such a
requirement must return `Self` (`method 'copied()' in non-final class 'Doc' must return 'Self'
to conform to protocol 'Copying'`; a `final class` may name itself instead), an initializer
meeting an initializer requirement must be `required` (`initializer requirement 'init(seed:)'
can only be satisfied by a 'required' initializer in non-final class 'Doc'`), and `Self(…)`
needs a `required` initializer. Still errors: a class relying on a protocol extension's
implementation of such a requirement, and, for a class in a hierarchy, a static or `async`
method requirement returning `Self` and one with `Self` inside another type (`-> [Self]`). An
`async` initializer requirement works in a hierarchy, throwing or not.

`Self` works the same in a class with no superclass or subclass, generic ones included:
`func copy() -> Self { Self(v) }`, `Self.init(v)` and `return self`. In such a class
`type(of: x).init(…)` constructs the class, which is `x`'s dynamic type too.

### `open` and other modules

As in Swift, `open` is the access level above `public`: an `open class` can be subclassed in
another module, and an `open` member can be overridden there. A `public` class that is not `open`
can be used by another module but not subclassed, and the members of an `open class` that are
not `open` cannot be overridden outside it:

```text
error: cannot inherit from non-open class 'Dog' outside of its defining module
error: overriding non-open instance method outside of its defining module
```

An `open class` dispatches even when its own module has no subclass of it. A library exports
its dispatch trait (`Animal__Class`), its field struct (`Animal__Fields`) and the part functions
of its initializers (`#[doc(hidden)]`), and a client's subclass implements the library's trait,
as a subclass in the same module would. An `open var` that is a stored property becomes
overridable storage, so that a client can override it with observers or accessors. See
[Modules](modules.md#subclassing-across-modules).

Class inheritance follows its [design](../../design/proposals/class-inheritance.md); overridden
`class` members and metatypes are described in [the classes design](../../design/classes.md),
section 14. A method
override can narrow its return type, as in Swift (`override func copy() -> Dog` where the base
returns `Animal`, or `Dog` where it returns `Animal?`); a call on a `Dog` returns a `Dog`. A
subscript or property override cannot narrow its type yet. These shapes are errors for now, each one saying so:
- conformances of a class in a hierarchy to the standard library protocols other than
  `Equatable`, `Hashable`, `Comparable`, `Error`, `Identifiable`, `Sendable`, `Codable`,
  `CustomStringConvertible` and `CustomDebugStringConvertible` (`Sequence`, …); protocols with
  associated types; a static requirement whose type mentions `Self` (`static func make() ->
  Self`), and any static requirement met by a generic class (other static requirements work,
  see [initializer requirements and metatypes](generics-and-protocols.md#initializer-requirements-and-metatypes));
- a client's subclass adopting a protocol whose requirement is met by a member of a library's
  class (declare the conformance in the library);
- a generic constraint to a class without subclasses (`T: Puppy`): use the type itself;
- generic or static subscripts in a hierarchy;
- a `where` clause on a generic class in a hierarchy that constrains more than its own type
  parameters (`where S.Element: Equatable`); `where T: P` works;
- a client's override of a library class's generic method, unless the method is `open` and has
  the shape below; an override of a generic method that is not `open` and uses its class's type
  parameters, in a subclass that fixes them (`IntBox: Box<Int>`); a member of a hierarchy that
  returns a `some` type.

Generic and `async` methods of the other classes of a hierarchy work, generic classes included,
and are dispatched on the object's class as in Swift. Another module's subclass can override an
`open` `async` method, and an `open` generic method whose type parameters are each constrained
by one protocol (`CustomStringConvertible`, or a protocol of the class's module whose `any P`
exists) and are only the types of parameters passed by value:

```swift
public protocol Labeled { var label: String { get } }
struct Tag: Labeled { let label: String }

open class Doc {
    open func stamp<T: CustomStringConvertible>(_ t: T) -> String { "doc#" + t.description }
    open func tag<L: Labeled>(_ l: L, times: Int) -> String { String(repeating: l.label, count: times) }
}

// (in a client module, this works the same)
final class Letter: Doc {
    override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "letter(\(t)) " + super.stamp(t) }
    override func tag<L: Labeled>(_ l: L, times: Int) -> String { "<" + super.tag(l, times: times) + ">" }
}

let d: Doc = Letter()
print(d.stamp(7), d.tag(Tag(label: "ab"), times: 2))
```

```output
letter(7) doc#7 <abab>
```

Such a method's bodies run with each type parameter bound to the erased value (`any Labeled`),
so code that asks for the parameter's type itself (`T.self`) sees the erased type.

```swift
class Box<T> {
    let value: T
    init(value: T) { self.value = value }
    func tag<U: CustomStringConvertible>(_ u: U) -> String { "box " + u.description }
    func load() async -> T { value }
}

class Labeled<T>: Box<T> {
    override func tag<U: CustomStringConvertible>(_ u: U) -> String { "labeled " + super.tag(u) }
}

final class IntBox: Box<Int> {
    override func load() async -> Int { (await super.load()) * 10 }
}

let boxes: [Box<Int>] = [Box(value: 1), Labeled(value: 2), IntBox(value: 3)]
for b in borrow boxes {
    print(b.tag("x"), await b.load())
}
```

```output
box x 1
labeled box x 2
box x 30
```

They can meet a protocol's requirements too. A protocol with a generic or `async` requirement
cannot be a Rust trait object, so the classes conform to it each on their own, and a call through
the protocol still reaches the object's override:

```swift
protocol Loader {
    func load() async -> String
    func tag<T: CustomStringConvertible>(_ t: T) -> String
}

class Source: Loader {
    func load() async -> String { "source" }
    func tag<T: CustomStringConvertible>(_ t: T) -> String { "s" + t.description }
}

final class Cache: Source {
    override func load() async -> String { "cached " + (await super.load()) }
    override func tag<T: CustomStringConvertible>(_ t: T) -> String { "c" + super.tag(t) }
}

func fetch<L: Loader>(_ l: L) async -> String { (await l.load()) + " " + l.tag(1) }

let s: Source = Cache()
print(await fetch(s))
```

```output
cached source cs1
```

```swift,fail
class Animal: Sequence {
    let name = "animal"
    init() {}
}

final class Dog: Animal {}
```

```error
the conformance of a class in a hierarchy to 'Sequence' is not supported in rustyswift yet
```

## How classes map to Rust

| Swift | Rust |
|---|---|
| the type `C` | `Rc<C>`, where the struct `C` is the object's storage |
| `let p: T` | a plain field `T` |
| `var p: T` | `Field<T>`, a cell with its own exclusivity check |
| `weak var p: C?` | `Field<WeakRef<C>>` |
| `unowned let p: C` | `Unowned<C>` |
| a method | `fn m(&self, …)` on the storage |
| `deinit` | `impl Drop` |
| `copy a` | `Rc::clone(&a)` |
| `a === b` | `Rc::ptr_eq` |
| a `Sendable` class `C` | `Arc<C>`, built with `alloc_sendable` (its properties are all `let`s) |

Every property access is one short access to its `Field`; no borrow is held across a method
body, so a method can call other methods on the same object.

## How this differs from Swift

- A few shapes of inheritance are still errors, among them overriding a generic `class func`;
  see [Inheritance](#inheritance) and
  [Type members and metatypes](#type-members-and-metatypes).
- A reference held in a variable moves; `copy` makes a second reference.
- A class is `Sendable` only under Swift 6's rules (a `final class` with only `let`s of Sendable
  types, see [Sendable](concurrency.md#sendable)); such a class is an `Arc`. Other class objects
  are not `Sendable` and cannot cross threads (`Rc` is `!Send`).
- A class cannot rely on a protocol extension's implementation of a requirement returning
  `Self` (an error: implement it in the class). See [`Self` results](#self-results).
- A class cannot declare `mutating` methods. It can declare subscripts, operators, and
  `willSet`/`didSet` observers on its stored properties.
- `is`, `as?` and `as!` from a class reference or `AnyObject` work only to class types. From an
  `any P` they also work to a struct, an enum or a standard type (see
  [Expressions](expressions.md#casts)).

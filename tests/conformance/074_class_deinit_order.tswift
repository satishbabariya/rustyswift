// deinit ordering: assignment releases the old object, arrays release removed elements,
// an owner releases its child after its own deinit body, swap exchanges references.
final class Res {
    let name: String

    init(_ name: String) {
        print("init \(name)")
        self.name = name
    }

    deinit {
        print("deinit \(name)")
    }
}

final class Owner {
    let label: String
    var child: Res?

    init(label: String, child: Res) {
        self.label = label
        self.child = child
    }

    deinit {
        print("owner \(label) deinit")
    }
}

func scoped() {
    let r = Res("local")
    print("using \(r.name)")
}

func run() {
    var slot: Res? = Res("a")
    slot = Res("b")
    print("replaced")
    slot = nil
    print("cleared", slot == nil)

    var list = [Res("x"), Res("y"), Res("z")]
    list.remove(at: 1)
    print("removed y")
    list.removeAll()
    print("emptied")

    scoped()
    print("after scoped")

    var owner: Owner? = Owner(label: "o1", child: Res("kid"))
    print(owner!.child!.name)
    owner = nil
    print("owner gone")

    var other: Owner? = Owner(label: "o2", child: Res("first"))
    other!.child = Res("second")
    print("child replaced")
    other = nil
    print("o2 gone")

    var swapA: Res? = Res("p")
    var swapB: Res? = Res("q")
    swap(&swapA, &swapB)
    print(swapA!.name, swapB!.name)
    swapA = nil
    print("after swapA nil")
    swapB = nil
    print("done")
}

run()

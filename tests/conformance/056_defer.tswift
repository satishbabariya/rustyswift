// defer runs on every exit path, in reverse order of declaration.
func work(_ name: String) {
    print("start \(name)")
    defer { print("end \(name)") }
    if name == "early" {
        print("returning early")
        return
    }
    print("working on \(name)")
}

func order() {
    defer { print("first defer runs last") }
    defer { print("second defer runs first") }
    print("body")
}

work("task")
work("early")
order()

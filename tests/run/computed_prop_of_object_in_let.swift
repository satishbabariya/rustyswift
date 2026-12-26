final class Box<T> { var value: T { didSet { print("set", value) } }; init(_ v: T) { value = v } }
final class C2 { private var _v = 0; var v: Int { get { _v } set { _v = newValue } } }
final class VM { let a = Box(0); let c = C2() }
let vm = VM()
vm.a.value += 1; vm.c.v = 5
print(vm.a.value, vm.c.v)

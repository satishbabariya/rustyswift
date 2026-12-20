// error: mutation of captured var 'point' in concurrently-executing code
// not-error: 'box'
// not-error: Future
// A captured struct is the task's own copy: changing its property is changing the variable.
// A property of a captured class object (also inside a struct, `box.inner.x`) is not.
struct Point { var x = 0 }
final class Box { var inner = Point() }
func run() async {
    var point = Point()
    let box = Box()
    let t = Task {
        box.inner.x += 1
        point.x += 1
    }
    await t.value
    print(point.x, box.inner.x)
}
await run()

// Reading and assigning through a Deref/DerefMut value: `.pointee`, and assigning to a call's
// result (#441)
let counter = std.sync.Mutex.new(0)
var guard_ = counter.lock().unwrap()
guard_.pointee += 1
guard_.pointee = guard_.pointee * 10
print(guard_.pointee)
drop(guard_)
print(counter.lock().unwrap())
var counts: std.collections.HashMap<String, Int> = std.collections.HashMap.new()
for w in ["a", "b", "a"] {
    counts.entry(w).or_insert(0) += 1
    counts.entry(w + "!").or_insert(0).pointee += 2
}
print(counts.get(borrow "a").copied(), counts.get(borrow "a!").copied())
let cell = std.cell.RefCell.new([1, 2])
cell.borrow_mut().pointee.append(3)
cell.borrow_mut() += [4]
print(cell.borrow().pointee)
let names = std.sync.Mutex.new(String("x"))
names.lock().unwrap() += "y"
print(names.lock().unwrap().pointee)
// a program type's own `pointee` is not affected
struct Cursor { var pointee: Int }
var c = Cursor(pointee: 1)
c.pointee += 1
print(c.pointee)

// error: a class reference is not `Copyable`: assigning or passing it moves it
// error: let b = copy a
// not-error: Rc
final class Account {
    var balance = 0
}

let a = Account()
let b = a
b.balance += 10
print(a.balance)

// error-at: model.swift:7
// error: cannot add `String` to `Int`
// not-error: __file
print(total(of: [Item(price: 2), Item(price: 3)]))

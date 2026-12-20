// error-at: main.swift:5
// error: 'code' is inaccessible due to 'fileprivate' protection level
// error-at: main.swift:6
// error: 'Ledger' initializer is inaccessible due to 'fileprivate' protection level
print(Vault().code)
let l = Ledger(entries: [1])
print(Vault().label(), l.count)

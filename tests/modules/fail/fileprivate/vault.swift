fileprivate func secret() -> Int { 42 }

struct Vault {
    fileprivate var code = 1234
}
// error-at: main.swift:5
// error: property `code` of `Vault` is inaccessible due to its protection level

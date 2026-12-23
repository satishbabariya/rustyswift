// A private member is visible in the extensions of its type in the same file only (SE-0169):
// an extension in another file does not see the type's, and the type does not see that
// extension's.
// error-at: vault.swift:4
// error-at: more.swift:3
// error: 'hidden' is inaccessible due to 'private' protection level
// error: 'code' is inaccessible due to 'private' protection level
let v = Vault()
print(v.open(), v.extra())

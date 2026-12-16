// error: 'Secret' is inaccessible due to 'private' protection level
struct Vault {
    private struct Secret {
        let code: Int
    }
}
let s = Vault.Secret(code: 1)
print(s.code)

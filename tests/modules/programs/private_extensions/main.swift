// `private` in a module of several files: each file's extension of a type sees its own private
// members and those of the other extensions in the same file; the type's declaration, in another
// file, sees its own.
var v = Vault()
v.store(5)
print(v.open(), v.extra(), v.audit())

var e = Engine()
e.create("a")
e.insert("a", 3)
e.insert("a", 4)
e.insert("b", 10)
print(e.name, e.sum("a"), e.sum("b"))
for h in e.history { print(h) }

// trap: global variable 'level' used before its declaration ran
// A function that uses a global of main.swift, called before the declaration runs.

func show() { print(level) }

print("start")
show()
var level = 3

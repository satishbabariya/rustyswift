// Property wrappers across the files of a module: `score` is a wrapped global of main.swift
// (initialized when its declaration runs); `log` and `adds` are another file's (initialized on
// first use); `Limits.top` is a wrapped static property, also initialized on first use.
@Clamped(0...10) var score = 3

func addScore(_ n: Int) { score += n }

print("start")
addScore(4)
record("four")
addScore(9)
record("nine")
print(score, $score, log, $log)
Limits.top -= 500
print(Limits.top, entries())

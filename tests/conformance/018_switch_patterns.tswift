// switch: ranges, lists, where clauses, tuples, partial ranges, characters.
func classify(_ n: Int) -> String {
    switch n {
    case Int.min..<0:
        return "negative"
    case 0:
        return "zero"
    case 1, 3, 5, 7, 9:
        return "small odd"
    case 2...10:
        return "small even"
    case let x where x % 100 == 0:
        return "hundreds"
    default:
        return "other"
    }
}

for n in [-5, 0, 3, 4, 10, 300, 55] {
    print(n, classify(n))
}

func quadrant(_ p: (Int, Int)) -> String {
    switch p {
    case (0, 0):
        return "origin"
    case (_, 0):
        return "x-axis"
    case (0, _):
        return "y-axis"
    case let (x, y) where x == y:
        return "diagonal"
    case (1..., 1...):
        return "first"
    case (..<0, 1...):
        return "second"
    default:
        return "elsewhere"
    }
}

print(quadrant((0, 0)), quadrant((5, 0)), quadrant((0, -2)), quadrant((3, 3)), quadrant((2, 9)), quadrant((-1, 4)), quadrant((-3, -4)))

func isVowel(_ c: Character) -> Bool {
    switch c {
    case "a", "e", "i", "o", "u":
        return true
    default:
        return false
    }
}

print("programming".filter { isVowel($0) })

func grade(_ score: Int) -> Character {
    switch score {
    case 90...:
        return "A"
    case 80..<90:
        return "B"
    case 70..<80:
        return "C"
    default:
        return "F"
    }
}

print([95, 85, 72, 10].map { grade($0) })
let pair = (true, false)
switch pair {
case (true, true):
    print("both")
case (true, false), (false, true):
    print("one")
case (false, false):
    print("neither")
}

// One-sided text range patterns (`..."f"`, `"p"...`) on String, Character and String? subjects
func bucket(_ s: String) -> String {
    switch s { case ..."f": return "low"; case "g"..<"p": return "mid"; case "p"...: return "high"; default: return "?" }
}
print(["apple", "kiwi", "zebra", "f"].map(bucket))
let c: Character = "x"
switch c { case "a"..."m": print("am"); case "n"...: print("nz"); default: print("other") }
let o: String? = "q"
switch o { case "p"...: print("p+"); default: print("no") }

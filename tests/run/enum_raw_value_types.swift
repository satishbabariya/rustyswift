enum S: String, CaseIterable { case alpha, beta = "B" }
enum N: Int { case one = 1, two }
print(S.allCases.map { $0.rawValue.uppercased() }, S.beta.rawValue.count, N.two.rawValue + 10, S.alpha.rawValue == "alpha")
let names = S.allCases.map(\.rawValue).joined(separator: "|"); print(names)
func f(_ s: S) -> String { s.rawValue + "!" }
print(f(.beta), [N.one, .two].map { $0.rawValue * 2 }.reduce(0, +))

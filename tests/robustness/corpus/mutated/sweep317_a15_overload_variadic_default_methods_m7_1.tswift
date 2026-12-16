class Logger {
    var lines: [String] = []
    func log(_ xs: Int..., sep: String = ",") { lines.append(xs.map { String($0) }.joined(separator: sep)) }
    func log(_ xs: Double..., sep: String = ",") { lines.append(xs.joined(separator: sep)) }
}
let lg = Logger()
lg.log(1, 2, 3)
lg.log("a", "b", sep: "-")
print(lg.lines)

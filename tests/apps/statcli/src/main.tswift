import Numerics

let script = """
# a small data set: hours studied vs. exam score
vec hours 1 2 2.5 3 4 4.5 5 6 7 8
vec score 52 55 61 60 68 70 74 79 85 91
summary hours
summary score
pct score 25
pct score 90
hist score 4
fit hours score
# linear algebra
mat A 2 1 -1 ; -3 -1 2 ; -2 1 2
show A
det A
rank A
solve A 8 -11 -3
inv A Ainv
show Ainv
mul A Ainv I
show I
mat S 1 2 ; 2 4
det S
rank S
inv S Sinv
mat R 1 2 3 ; 4 5 6
mul R A RA
show RA
mul A R bad
vars
# mistakes
summary nothing
det hours
vec broken 1 two 3
fit hours
frobnicate
vec flat 1 1 1 1 1 1 1 1 1 1
fit flat score
fit hours flat
"""

let session = Session()
var errors = 0
for line in script.split(separator: "\n") {
    let text = String(line)
    if text.hasPrefix("#") {
        session.emit("")
        session.emit(text)
        continue
    }
    session.emit("> " + text)
    do {
        try execute(text, in: session)
    } catch let e as CommandError {
        errors += 1
        session.emit("error: \(e)")
    } catch let e as MatrixError {
        errors += 1
        switch e {
        case .singular: session.emit("error: matrix is singular")
        case .shape(let what): session.emit("error: shape mismatch: \(what)")
        }
    } catch let e as StatsError {
        errors += 1
        switch e {
        case .empty: session.emit("error: not enough data")
        case .mismatched(let a, let b): session.emit("error: \(a) xs but \(b) ys")
        case .constant: session.emit("error: x values are all equal")
        }
    } catch {
        errors += 1
        session.emit("error: \(error)")
    }
}
for l in session.log { print(l) }
print("")
print("\(session.log.count) lines, \(errors) errors")

// `error as? E`, `as!`, `is` on a caught or stored `any Error`, also after an enum-case catch clause
enum TxError: Error, Equatable { case noFunds(need: Int), sameAccount }
func t(_ x: Int) throws { if x == 0 { throw TxError.sameAccount }; if x == 1 { throw TxError.noFunds(need: 3) } }
for x in [0, 1, 2] {
    do { try t(x) }
    catch TxError.noFunds(let need) { print("short by", need) }
    catch { print("error:", error, error as? TxError == .sameAccount, error is TxError) }
}
do { try t(0) } catch { let e = error as! TxError; print(e) }
let stored: Error = TxError.noFunds(need: 1)
if let te = stored as? TxError, case .noFunds(let n) = te { print("stored", n) }

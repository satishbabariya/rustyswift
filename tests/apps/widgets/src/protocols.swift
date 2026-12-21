protocol ViewDelegate: AnyObject {
    func viewDidLayout(_ view: View)
    func view(_ view: View, didReceiveTap point: (Int, Int)) -> Bool
}

extension ViewDelegate {
    func viewDidLayout(_ view: View) {}
}

protocol Focusable: AnyObject {
    var isFocused: Bool { get set }
    func focusChanged()
}

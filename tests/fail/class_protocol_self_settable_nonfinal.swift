// error: property 'link' in non-final class 'B' must specify type 'Self' to conform to protocol 'Node'
// error: property 'next' in non-final class 'B' must specify type 'Self' to conform to protocol 'Node'
protocol Node: AnyObject {
    var link: Self? { get set }
    var next: Self? { get }
}
class B: Node {
    var link: B?
    var next: B? { nil }
}

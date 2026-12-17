// error: `weak` is only supported on the stored properties of a class in rustyswift
final class Node {}

struct Holder {
    weak var node: Node?
}

import Model
import Geometry

public class Store {
    var items: [Item] = []
    public init() {}
    public func add(_ item: Item) { items.append(item) }
    public func nearest(to p: Point) -> String? {
        items.min { $0.at.distance(to: p) < $1.at.distance(to: p) }?.name
    }
    public var count: Int { items.count }
}

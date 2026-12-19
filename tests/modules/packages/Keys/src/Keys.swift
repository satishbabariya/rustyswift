public protocol Identifiable { var key: Int { get } }
public func keys<T: Identifiable>(_ xs: [T]) -> [Int] { xs.map { $0.key } }

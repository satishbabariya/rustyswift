final class TreeNode<T: Comparable> { var value: T; var left: TreeNode?; var right: TreeNode?
  init(_ v: T) { value = v }
  func insert(_ v: T) { if v < value { if let l = left { l.insert(v) } else { left = TreeNode(v) } } else { if let r = right { r.insert(v) } else { right = TreeNode(v) } } }
  var inorder: [T] { (left?.inorder ?? []) + [value] + (right?.inorder ?? []) }
  var height: Int { 1 + max(left?.height ?? 0, right?.height ?? 0) }
  func contains(_ v: T) -> Bool { v == value || (v < value ? left?.contains(v) ?? false : right?.contains(v) ?? false) } }
let root = TreeNode(50); [30, 70, 20, 40, 60, 80, 35].forEach(root.insert)
print(root.inorder, root.height, root.contains(35), root.contains(36))
let words = TreeNode("m"); ["c", "x", "a"].forEach { words.insert($0) }; print(words.inorder)
final class LRU<K: Hashable, V> { private var order: [K] = []; private var store: [K: V] = [:]; let cap: Int
  init(cap: Int) { self.cap = cap }
  subscript(k: K) -> V? { get { guard let v = store[k] else { return nil }; order.removeAll { $0 == k }; order.append(k); return v }
    set { if let v = newValue { if store[k] == nil && store.count == cap { let old = order.removeFirst(); store[old] = nil }; store[k] = v; order.removeAll { $0 == k }; order.append(k) } else { store[k] = nil; order.removeAll { $0 == k } } } }
  var keys: [K] { order } }
let c = LRU<String, Int>(cap: 2); c["a"] = 1; c["b"] = 2; _ = c["a"]; c["c"] = 3
print(c.keys, c["b"] as Any, c["a"] ?? 0); c["a"] = nil; print(c.keys)

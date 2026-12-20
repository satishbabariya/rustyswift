public func report(_ c: Counter) -> String {
    "count: \(c.count)"
}

public func fresh() -> Counter { Counter(count: 0) }

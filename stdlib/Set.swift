// The `Set` algebra, written in RustySwift (the crate `rustyswift_core`;
// docs/design/proposals/stdlib-in-rustyswift.md §2.8). Swift's own versions are in its stdlib's
// `Set.swift` and `SetAlgebra.swift`.
//
// Each operation takes any sequence of the set's elements: an Array, a Set, a range or a
// `borrow s` argument (§5.2). `for e in borrow other` reads `other`'s elements in place, so an
// element is copied only where it is kept (inserted), not as it is read. The operations that
// return a new set repeat their mutating twin's loop rather than call it: a sequence parameter
// passed on is a sequence of copies.

extension Set {
    /// The elements of this set and of `other`.
    @_silgen_name("ts_union")
    public func union<S: Sequence>(_ other: S) -> Set<Element> where S.Element == Element {
        var result = copy self
        for e in borrow other {
            if !result.contains(e) {
                result.insert(e)
            }
        }
        return result
    }

    /// The elements of this set that are also in `other`.
    @_silgen_name("ts_intersection")
    public func intersection<S: Sequence>(_ other: S) -> Set<Element> where S.Element == Element {
        let other = Set(other)
        var result = Set<Element>()
        for e in borrow self {
            if other.contains(e) {
                result.insert(e)
            }
        }
        return result
    }

    /// The elements of this set that are not in `other`.
    public func subtracting<S: Sequence>(_ other: S) -> Set<Element> where S.Element == Element {
        var result = copy self
        for e in borrow other {
            result.remove(e)
        }
        return result
    }

    /// The elements of this set or of `other`, but not of both.
    public func symmetricDifference<S: Sequence>(_ other: S) -> Set<Element> where S.Element == Element {
        var result = copy self
        for e in Set(other) {
            if result.remove(borrow e) == nil {
                result.insert(consume e)
            }
        }
        return result
    }

    /// Adds the elements of `other` that are not in this set.
    public mutating func formUnion<S: Sequence>(_ other: S) where S.Element == Element {
        for e in borrow other {
            if !contains(e) {
                insert(e)
            }
        }
    }

    /// Removes the elements that are not in `other`.
    public mutating func formIntersection<S: Sequence>(_ other: S) where S.Element == Element {
        let other = Set(other)
        retain { other.contains($0) }
    }

    /// Removes the elements of `other`.
    public mutating func subtract<S: Sequence>(_ other: S) where S.Element == Element {
        for e in borrow other {
            remove(e)
        }
    }

    /// Removes the elements that are also in `other`, and adds those that are not.
    public mutating func formSymmetricDifference<S: Sequence>(_ other: S) where S.Element == Element {
        for e in Set(other) {
            if remove(borrow e) == nil {
                insert(consume e)
            }
        }
    }

    /// Whether every element of this set is in `other`.
    public func isSubset<S: Sequence>(of other: S) -> Bool where S.Element == Element {
        let other = Set(other)
        return count <= other.count && _contains(other, allOf: self)
    }

    /// Whether every element of this set is in `other`, and `other` has more.
    public func isStrictSubset<S: Sequence>(of other: S) -> Bool where S.Element == Element {
        let other = Set(other)
        return count < other.count && _contains(other, allOf: self)
    }

    /// Whether every element of `other` is in this set.
    public func isSuperset<S: Sequence>(of other: S) -> Bool where S.Element == Element {
        for e in borrow other {
            if !contains(e) {
                return false
            }
        }
        return true
    }

    /// Whether every element of `other` is in this set, and this set has more.
    public func isStrictSuperset<S: Sequence>(of other: S) -> Bool where S.Element == Element {
        let other = Set(other)
        return count > other.count && _contains(self, allOf: other)
    }

    /// Whether this set and `other` have no element in common.
    public func isDisjoint<S: Sequence>(with other: S) -> Bool where S.Element == Element {
        for e in borrow other {
            if contains(e) {
                return false
            }
        }
        return true
    }
}

/// Whether `set` holds every element of `elements`.
func _contains<Element: Hashable>(_ set: borrowing Set<Element>, allOf elements: borrowing Set<Element>) -> Bool {
    for e in borrow elements {
        if !set.contains(e) {
            return false
        }
    }
    return true
}

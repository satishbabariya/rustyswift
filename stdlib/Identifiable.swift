// `Identifiable.swift`: Swift's `Identifiable`, a value with a stable identity. A type of the
// program's own conforms through its `id` property, which generic code reads as `x.id`.

/// A class of entities whose instances have a stable identity.
public protocol Identifiable {
    /// The type of the identity.
    associatedtype ID: Hashable
    /// The stable identity of the entity.
    var id: ID { get }
}

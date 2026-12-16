# Stored property types from static members (#267)

The driver now runs stored-property inference (#124) until a round changes nothing, at most
8 rounds, rebuilding the index after each round. Before, it ran once.

A property whose initializer reads a static that is itself inferred,
`var balance = Money.zero` with `static let zero = Money(cents: 0)`, failed when the
property's type was walked before `Money`. In the first round `zero` had no type yet. In the
second round it does.

Each round only adds annotations to properties that had none, so the loop ends. The bound
only limits chains of statics that reference each other.

# Pruning finished child tasks in amortized O(1) (#319)

A task keeps its child tasks so that cancelling it reaches them. Finished children (held by
nothing but the list) are removed from the list. Before, every `add_child` scanned the whole list
to do this, so a task group with n children was O(n²).

Now finished children are removed only when the list is full and would otherwise grow
(`push_child`). The scan then runs once per doubling of the list, which makes adding a child
amortized O(1). A task group's own list of children is pruned the same way; before, it was never
pruned. Cancellation is unchanged: every live child is still in the list.

Actors benchmark (`tests/bench`, 200,000 children): 0.63 s → 0.21 s; the Rust baseline is 0.10 s.

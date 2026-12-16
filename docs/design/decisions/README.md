# Decision notes

Each change that settles a design question adds a short note here, in a new file named
`<issue>-<slug>.md` (for example `201-existential-copies.md`): the decision, how it is lowered,
and its deviations from Swift. One new file per change keeps parallel pull requests from
conflicting in `docs/DESIGN.md`.

The notes are folded into [`docs/DESIGN.md`](../../DESIGN.md) periodically, into the section for
their topic, and then deleted. A user-visible deviation also goes into
[`docs/book/differences-from-swift.md`](../../book/differences-from-swift.md) in the same change.

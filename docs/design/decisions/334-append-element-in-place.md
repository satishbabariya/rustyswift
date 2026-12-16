# 334: `s += words[i]` appends the element in place

`s += words[i]` is now lowered as
`{ let __h = i; s += &*Subscript::ts_at(&words, __h) }`.

Before, it was `s += &SubscriptGet::ts_get(&words, i)`, which cloned the element into a temporary
first. `String: AddAssign<&str>`, so a borrow of the element is enough.

It applies only when all of these hold:

- the target is a plain name;
- the array is a different local, not a global and not an implicit `self` member;
- the array's type is `[String]`;
- the index is an `Int`.

Under these conditions the shared borrow of the array cannot overlap the mutable borrow of the
target.

The index is hoisted, so it is evaluated before the append. Swift evaluates the target first,
but a plain name has no side effects, so the order of observable effects is the same. An
out-of-range index traps with the same message as before.

The rest is unchanged. That covers other targets such as `xs[0] += ys[1]` and `self.s += …`, and
other element types. `ws[0] += ws[1]`, which is rejected today, is #335.

Wordfreq benchmark: the callgrind instruction count goes from 7.22 G to 6.49 G (−10%). Wall time
(best of 5) goes from 0.586 s to 0.545 s.

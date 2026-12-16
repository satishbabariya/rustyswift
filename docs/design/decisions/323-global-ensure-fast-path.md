# 323: inline the initialized check of global cells

Every access to a global cell (`Global<T>`: read, write or modify) first checks that the value is
initialized, and runs a lazy initializer if it isn't. That check used to live in one function
together with the whole initialization path: the thread claim, the trap messages and the
initializer call. The function was too big to inline, so each global access paid for a call.

`ensure` is now split in two:

- an `#[inline]` fast path: a `try_borrow` and a tag test;
- a `#[cold]`, `#[inline(never)]` `ensure_slow` with the old body.

`shared`, `exclusive` and `value_mut` are marked `#[inline]`.

The semantics stay the same. The same states lead to the same traps in the same order, and the
fast path returns only in the two cases where the old code also returned at once: the value is
initialized, or an access is in progress.

Callgrind instruction counts on the #307 benchmarks:

| benchmark | before | after | change |
|---|---|---|---|
| wordfreq | 7.66 G | 7.22 G | −5.8% |
| sorting | 3.77 G | 3.61 G | −4.3% |
| graph | 1.82 G | 1.63 G | −10.4% |

# Borrow and naming gaps found by the scale test (#257, #259, #264)

- **#264.** A mutating subscript access whose index is computed,
  `rows[rows.count - 1].append(x)`, is lowered as
  `(*{ let __h = rows.ts_count() - 1; Subscript::ts_at_mut(&mut rows, __h) })`. The index is
  evaluated before `&mut rows` is taken, as Swift evaluates it. An explicit `&mut` argument is
  not a two-phase borrow, so reading `rows` inside the call's arguments conflicted. Integer
  literals and plain names are passed directly, as before.
- **#259.** Reading `d[k, default: v]` copies a named key, like `d[k]` does, so the key stays
  usable. The place form, `d[k, default: v] += 1`, still takes the key, because it may insert it.
- **#257.** A function or method whose base name is `drop` and whose parameters are all
  unlabeled is mangled to `ts_drop`. Otherwise `obj.drop(n)` on a class reference (`Rc<C>`)
  resolves to `Drop::drop`, an explicit destructor call (E0040). Rust code that calls such a
  tswift method uses the name `ts_drop`.

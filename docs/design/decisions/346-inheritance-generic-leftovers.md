# Generic hierarchies: `where`, `Equatable`/`Hashable`, other modules (#346)

Step 7 ([note](346-inheritance-step7.md)) left three shapes of generic class hierarchies as
errors. This change implements them.

**`where` clauses.** The impls at the end of the crate (`hier_impls`) are written as text from a
class's generics (`HierClass::generics_text`). A `where T: P` predicate on a type parameter is
moved onto the parameter (`merge_where_into_params`), so that `class Shelf<T> where T: Named` is
lowered as `Shelf<T: Named + Clone + 'static>`, and the text carries the bound into every impl,
trait and storage. A predicate on anything else (`where S.Element: Equatable`) is still an error,
which says so: it would have to be carried as a where clause through the text impls and the
substitutions of the subclasses' arguments.

**`Equatable` and `Hashable`.** `class_eq_impls` writes the `PartialEq`, `Eq` and `Hash` impls of a
generic class, or of a subclass of one, with the class's generics: `impl<T: …> PartialEq for
Node<T>` and, for a dispatch class, `for dyn Node__Class<T>`. The `==` body function is an
inherent function of `Node<T>`. A subclass with fixed arguments (`IntNode: Node<Int>`) gets the
impls without parameters, as before.

**Another module's generic class.** `extern_hier_class` reads the library class's generics from
its declaration, lowers them as the library did, and records them in `HierClass`, which is all the
impl shapes of step 7 needed. A client's `StrBox: Box<String>`, `Labeled<T>: Box<T>` and a
subclass of a library's two-parameter class with a `where` clause work
(`tests/modules/packages/BoxesApp`). The `BadBoxesApp` test of the old error is removed.

**Generic leaf storage.** A generic class without subclasses whose parameter no field uses
(`class Marker<X>: Base`) was a Rust error (unused parameter). Its storage now has the
`__ts_params: PhantomData<(X,)>` field that dispatch classes' field structs already had.

**Tests:** `tests/run/inheritance_generic_constraints`, `tests/fail/inherit_generic_errors`
(what is still an error), `tests/modules/packages/BoxesApp`.

**Lowering identity.** Only generic classes in hierarchies are affected, so programs without them
lower as before.

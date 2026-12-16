# #120: `Sequence` and `Collection` constraints and extensions

## Decision

- **Constraints.** `S: Sequence` and `C: Collection` lower to the runtime trait
  `::tswift_rt::Sequence`:

  ```rust
  pub trait Sequence: IntoIterator<Item = <Self as Sequence>::Element> {
      type Element;
  }
  ```

  It has a blanket impl for every `IntoIterator`. So `S.Element` is `S::Element`, and `for x in s` yields `S::Element` values through the existing `ForIn` machinery.
- **Extensions.** `extension Sequence { … }` and `extension Collection { … }` are lowered as an `extension Array { … }`: an extension trait generic over `Element`, implemented for `Vec<Element>`. The trait also gets a `String` impl, `impl<Element> Ext<Element> for String where Vec<Element>: Ext<Element>, String: ToSwiftArray<Element = Element>`. Each of its methods delegates to the Array impl on `ts_array(self)`, the String's Characters. The where clause makes the String methods available only when `Character` satisfies the extension's constraints.
- **Iterating `self`.** `for x in self` in a method that borrows `self` iterates `Clone::clone(&*self)`, a copy, as in Swift. Before, it moved out of the borrow.

## Deviations

- The String impl is omitted when any member is `mutating`, returns `Self`, or has a parameter pattern that is not an identifier.
- Other sequences (Sets, Dictionaries, ranges) do not get the extension's members.
- Same-type requirements (`where S.Element == Int`) remain unsupported.

// A class's operator is a trait of the lowering's own (`__TsOp_add`): applied to an operand of
// another type, rustc's "the trait bound `Hub: __TsOp_add<Money>` is not satisfied" is said as
// Swift says it, with no generated name in the error or its notes.
// error: binary operator `+` cannot be applied to operands of type `Hub` and `Money`
// error: invalid redeclaration of operator `-` for type `Money`
// not-error: __TsOp
// not-error: protocol operator
// not-error: no type conforms to this protocol yet
final class Money {
    let cents: Int
    init(cents: Int) { self.cents = cents }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: b.cents - a.cents) }
}
final class Hub {}
let total = Hub() + Money(cents: 1)
print(total)

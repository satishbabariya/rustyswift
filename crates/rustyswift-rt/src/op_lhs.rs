//! A protocol's operator requirement whose left operand is another type than `Self`
//! (`static func * (lhs: Double, rhs: Self) -> Self`) is a supertrait `TsLMul<f64, Output = Self>`
//! of the protocol's trait: unlike a `where f64: Mul<Self>` clause, a supertrait holds for
//! every `T: P` in a generic function, which calls the operator as `TsLMul::ts_l(k, v)`. Any type
//! with Rust's operator (`impl Mul<Vec2> for f64`) has it.

macro_rules! lhs_op {
    ($name:ident, $op:ident, $m:ident) => {
        pub trait $name<L> {
            type Output;
            fn ts_l(lhs: L, rhs: Self) -> Self::Output;
        }
        impl<L: ::std::ops::$op<R>, R> $name<L> for R {
            type Output = <L as ::std::ops::$op<R>>::Output;
            #[inline]
            fn ts_l(lhs: L, rhs: Self) -> Self::Output {
                ::std::ops::$op::$m(lhs, rhs)
            }
        }
    };
}

lhs_op!(TsLAdd, Add, add);
lhs_op!(TsLSub, Sub, sub);
lhs_op!(TsLMul, Mul, mul);
lhs_op!(TsLDiv, Div, div);
lhs_op!(TsLRem, Rem, rem);

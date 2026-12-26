//! # rustyswift-rt: the rustyswift runtime
//!
//! Swift-named APIs (`append`, `count`, `isEmpty`, `map`, …) as extension traits
//! over Rust std types. The compiler injects `use ::rustyswift_rt::prelude::*;`
//! into every crate and lowers Swift member calls to Rust method calls of the
//! same (mangled) name.
//!
//! ## Conventions
//! * Swift `Int` is `i64`: every count, index and offset is `i64`.
//! * A property is a zero-argument method: `xs.count` → `xs.ts_count()`.
//! * Labels are mangled: `insert(_:at:)` → `insert___at`, `reduce(into:_:)` → `reduce__into_`.
//! * Collection results are owned `Vec`s (Swift `Array`) and `String`s.
//! * Element closures receive elements **by value** (a clone, Swift copy
//!   semantics), so `{ $0 > 2 }` and `{ $0.name }` type-check. Comparator
//!   closures (`sorted(by:)`, `sort(by:)`, `min(by:)`, `max(by:)`) receive `(&T, &T)`.
//!   `reduce(into:_:)` passes the accumulator as `&mut U`.
//!
//! ## Renamed Swift names
//! The Swift names below collide with an inherent method or a std-prelude
//! trait method on some receiver type (inherent methods and earlier autoderef
//! steps win, and same-step trait methods are ambiguous). The compiler must
//! rename them **by name, regardless of receiver type**, at every member
//! reference (instance and static) **and** at every declaration of a user
//! method or protocol requirement with that mangled name, so user types stay
//! consistent:
//!
//! | Swift (mangled) | Rust | colliding with |
//! |---|---|---|
//! | `append` | `ts_append` | `Vec::append(&mut Vec)` |
//! | `count` | `ts_count` | `Iterator::count` (ranges) |
//! | `contains` | `ts_contains` | `[T]::contains(&T)`, `str::contains(Pattern)`, `Range::contains(&T)` |
//! | `first` | `ts_first` | `[T]::first() -> Option<&T>` |
//! | `last` | `ts_last` | `[T]::last()`, `Iterator::last` |
//! | `map` | `ts_map` | `Iterator::map` (ranges). `Option`/`Result` get `ts_map` too |
//! | `filter` | `ts_filter` | `Iterator::filter`, `Option::filter` |
//! | `reduce` | `ts_reduce` | `Iterator::reduce` |
//! | `min` / `max` | `ts_min` / `ts_max` | `Ord::min`/`Ord::max` (`Vec`, `String`, integers), `Iterator` |
//! | `sort` | `ts_sort` | `[T]::sort` (requires `Ord`, so it rejects `[Double]`) |
//! | `keys` / `values` | `ts_keys` / `ts_values` | `HashMap::keys`/`values` (iterators) |
//! | `capacity` | `ts_capacity` | `Vec::capacity -> usize` |
//! | `insert` (1 argument) | `ts_insert` | `HashSet::insert -> bool` (Swift: `(inserted:memberAfterInsert:)`) |
//! | `remove` (1 argument) | `ts_remove` | `HashSet::remove -> bool` (Swift: `Element?`) |
//! | `union` / `intersection` | `ts_union` / `ts_intersection` | `HashSet::union`/`intersection` (iterators) |
//! | `round` (0 arguments) | `ts_round` | `f64::round`, which returns a value instead of mutating (the core's) |
//!
//! Arity overloads (Swift default arguments) are renamed by `(name, argc)`:
//! `dropFirst`/1 → `ts_dropFirst_1`, `dropLast`/1 → `ts_dropLast_1`,
//! `removeFirst`/1 → `ts_removeFirst_1`, `removeLast`/1 → `ts_removeLast_1`,
//! `rounded`/1 → `ts_rounded_1` (the core's), `round`/1 → `ts_round_1` (methods), and
//! `min`/3 → `ts_min_3`, `min`/4 → `ts_min_4`,
//! `max`/3 → `ts_max_3`, `max`/4 → `ts_max_4` (free functions; all of them, and `min` and `max`
//! themselves, are in `rustyswift_core`, the standard library's RustySwift part, `stdlib/`).
//! Free function calls (`min(a, b)`, `max(a, b)`) are **not** renamed.
//!
//! `reverse`, `signum` and Rust-only names are not wrapped: the std inherent
//! methods already have Swift's meaning.
//!
//! ## Compiler hooks besides methods
//! * `print(x)` / `"\(x)"`: [`Describe`]; user structs and enums implement
//!   [`SwiftDescription`] through [`Mirror`] (`docs/DESIGN.md`, "Printing user types").
//! * `String(x)`: [`StringInit`] (`String([Character])` concatenates).
//! * `Array(x)` / `Set(x)`: [`ts_array`] / [`ts_set`]; `Dictionary(…)` initializers
//!   are associated functions (`HashMap::init__uniqueKeysWithValues`, `init__grouping_by`).
//! * `Int(text)` / `Double(text)`: [`ts_convert`] returns an `Option` for text sources.
//! * Array/String `+`, `+=`: [`ts_concat`], [`ts_concat_assign`], or the [`Plus`] /
//!   [`PlusAssign`] hooks when an operand type is unknown.
//! * `&+`, `&-`, `&*`, `&<<`, `&>>`: [`ts_wrapping_add`] and friends.
//! * `pattern ~= value` with a range pattern: [`ts_pattern_match`] (any other `~=` is `==`).
//! * `type(of: x)`: [`ts_type_of`], a [`Metatype`] that prints the type's name.
//! * `Bool(text)`: [`ts_bool_init`].
//! * `struct G: RandomNumberGenerator`: an impl of [`RandomNumberGenerator`] that forwards to
//!   the type's own `next()`; see [`random`].
//!
//! ## Subscripts
//! See [`Subscript`], [`SubscriptGet`], [`SubscriptSet`], [`SubscriptDefault`].
//!
//! ## Strings
//! A `String`'s elements are [`Character`]s (extended grapheme clusters), and
//! text compares by canonical equivalence (see [`unicode`], [`string`],
//! [`character`]). The compiler hooks are [`Cmp`] for `==`/`<`/…, [`ForIn`]
//! for `for c in s`, [`ts_matches`] for text patterns and
//! [`Character::from`] for values in `Character` slots: see [`compare`] and
//! `docs/DESIGN.md` ("Unicode strings").

#![allow(non_snake_case, incomplete_features, internal_features)]
#![feature(auto_traits, negative_impls, ptr_metadata, specialization, core_intrinsics, rustc_attrs, trusted_len, unboxed_closures, fn_traits, coerce_unsized, unsize)]
// `_isDebugAssertConfiguration()` is evaluated in the program that inlines it (`functions.rs`)
#![rustc_preserve_ub_checks]

mod util;

pub mod any_value;
pub use any_value::{
    AnyBoxDescribed, AnyBoxPlain, AnyBoxer,
    SwiftAny, SwiftAnyEq, SwiftConforms, ts_any, ts_any_conforming, ts_any_conforming_described, ts_any_described, ts_any_described_with_conforms, ts_any_object, ts_any_set_object,
    ts_any_with_conforms, ts_conformance,
};
pub mod opened;
pub use opened::{TsOpen, ts_open_arg, ts_opened};
pub mod array;
pub mod character;
pub mod class;
pub mod collection;
pub mod compare;
pub mod concat;
pub mod describe;
pub mod dictionary;
pub mod element_ref;
pub mod errors;
pub mod functions;
pub mod global;
pub mod hasher;
pub mod key_path;
pub mod labeled;
pub mod numeric;
pub mod numeric_protocols;
pub mod op_lhs;
pub use op_lhs::{TsLAdd, TsLDiv, TsLMul, TsLRem, TsLSub};
pub mod optional;
pub mod convert;
pub mod promote;
pub mod random;
pub mod lazy;
pub mod lazy_var;
pub mod sequence;
pub mod set;
pub mod slice;
pub mod sendable;
pub use sendable::SwiftSendable;
pub mod sync_field;
pub use sync_field::SyncField;
pub mod shared_fn;
pub mod string;
pub mod subscript;
pub mod task;
pub mod tuple;
pub mod unicode;
pub mod unref;
pub mod unbox;

pub use character::{Character, UnicodeScalarInit, char_pattern, ts_unicode_scalar};
pub use class::{
    AnyObject, Class, ClassMeta, ClassObject, ClassType, Field, ObjectIdentifier, ObjectRef, RefPtr, SelfRef, SendableSelfRef, StrongRef, Unowned, WeakRef,
    KeepAlive, alloc, alloc_sendable, swift_type_name, ts_downcast, ts_downcast_dyn, ts_downcast_dyn_object, ts_downcast_object, ts_downcast_send_object, ts_identical, ts_any_cast, ts_is_kind, ts_object_of, ts_self_object, TsAnyCast, TsObjectOf, TsSelfHandle,
    ClassError, ts_error_object,
    ts_downcast_arc, ts_downcast_shared, ts_downcast_shared_object, ts_keep_alive, ts_object_addr, ts_share, ts_strong, RcWeak, SharedObject, SharedRevive,
};
pub use errors::{
    AnyError, SwiftError, ts_err_ref, Catch, CatchDyn, CatchSame, ts_result_catching, ts_try_opt, ts_try_pred, ts_try_run, ts_try_top, ts_try_unit, ts_try_unwrap_all,
    ts_try_val, ts_uncatch, ts_unhandled,
};
pub use compare::{Cmp, CmpOperand, StringKey, ts_cmp, ts_eq, ts_hash, ts_matches, ts_pattern_ref};
pub use string::{Characters, ForIn, IntoCharacters, ts_byte_slice};
pub use describe::{
    AnyDescription, CharacterSequence, ts_describe_any, ts_conditional_description, TsConditionalDescription, DebugDescribe, DebugDescribeContainer, DebugDescribeDebug, DebugDescribeDisplay, DebugDescribeSwift, Describe,
    DescribeContainer, DescribeDebug, RustContainer, DescribeDisplay, DescribeSwift, MODULE_NAME, Mirror, StringInit, SwiftDescription, TypeName, Metatype, ts_type_of, ErasedMetatype, ts_erased_type_of, ts_erased_type_named, ClassMetatype, ts_object_type_of, ts_metatype, ts_erased_metatype,
};
pub use concat::{Plus, PlusAssign, SwiftConcat, SwiftConcatAssign, ts_concat, ts_concat_assign};
pub use numeric::{
    FloatingPointRoundingRule, FloatingPointSign, ts_masking_shl, ts_masking_shr, ts_wrapping_add, ts_wrapping_add_assign,
    ts_wrapping_mul, ts_wrapping_mul_assign, ts_wrapping_sub, ts_wrapping_sub_assign,
};
pub use sequence::{AnyIterator, AnySequence, ClassIter, ClassSeq, IteratorProtocol, SeqRef, Sequence, SequenceView, SwiftElements, ViewRef, StrSeq, IntoStrSeq, SeqCopy, ts_str_seq, SwiftClassIterator, SwiftClassSequence, SwiftPatternMatch, ToSwiftArray, ts_array, ts_pattern_match, ts_sequence_array, ts_sequence_set, ts_range_contains, ts_range_is_empty, RangeIsEmpty, ts_set, ts_borrowed_seq, OwnedItem, SequenceOf, SequenceOnce, ElementOf, SeqOf, SeqOfIter, Enumerating, EnumeratingSeq, EnumeratingOnce, Lent, LentRef, LentValue};
pub use lazy::{Lazy, SwiftLazy};
pub use lazy_var::LazyVar;
pub use functions::ts_command_line_arguments;
pub use numeric_protocols::{
    AdditiveArithmetic, BinaryFloatingPoint, BinaryInteger, FixedWidthInteger, FloatingPoint, Numeric, SignedInteger, SignedNumeric, UnsignedInteger, ts_float_literal,
    ts_int_convert, ts_int_literal,
};
pub use shared_fn::{ts_shared_fn0, ts_shared_fn1, ts_shared_fn2, ts_shared_fn3, ts_shared_fn4, ts_shared_fn5, ts_shared_fn6};
pub use shared_fn::{ts_send_fn0, ts_send_fn1, ts_send_fn2, ts_send_fn3, ts_send_fn4, ts_send_fn5, ts_send_fn6};
pub use shared_fn::{ts_unsend_fn0, ts_unsend_fn1, ts_unsend_fn2, ts_unsend_fn3, ts_unsend_fn4, ts_unsend_fn5, ts_unsend_fn6};
pub use shared_fn::{ts_async_fn_ref0, ts_async_fn_ref1, ts_async_fn_ref2, ts_async_fn_ref3, ts_async_fn_ref4, ts_async_fn_ref5, ts_async_fn_ref6};
pub use shared_fn::{AsyncFnFuture, ts_shared_async_fn0, ts_shared_async_fn1, ts_shared_async_fn2, ts_shared_async_fn3, ts_shared_async_fn4, ts_shared_async_fn5, ts_shared_async_fn6};
pub use convert::{ConvertFrom, ts_bool_init, ts_convert};
pub use promote::{Promote, PromoteOptional, PromoteValue};
pub use unref::{Owned, OwnedKeep, OwnedRef, Unref, UnrefCopy, UnrefKeep};
pub use slice::ArraySlice;
pub use collection::{
    BidirectionalCollection, Collection, IndexingIter, IndexingIterator, MutableCollection, RandomAccessCollection, RangeReplaceableCollection, ts_collection_array, Slice, SliceBounds, ts_slice, ts_string_of_chars,
};
pub use random::{RandomNumberGenerator, SystemRandomNumberGenerator};
pub use task::{AsyncIteratorProtocol, AsyncSequence};
pub use global::Global;
pub use hasher::{HashFloat, HashUnordered, Hasher, ts_hash_map_by, ts_hash_set_by};
pub use set::SwiftOptionSet;
pub use key_path::{KeyPath, KeyPathKind};
pub use subscript::{MutableSubscript, Subscript, SubscriptDefault, SubscriptGet, SubscriptSet};

/// Everything a rustyswift crate needs in scope: every extension trait (imported
/// anonymously, so the names do not pollute the user's namespace), the
/// [`Describe`] print hook, and the Swift free functions.
pub mod prelude {
    pub use crate::element_ref::SwiftElementRef as _;
    pub use crate::task::CancellationError;
    pub use crate::array::{SwiftArray as _, SwiftMutableCollection as _, SwiftRepeating as _};
    pub use crate::character::{Character, SwiftCharacter as _, SwiftUnicodeScalar as _};
    pub use crate::compare::{CmpOperandKeep as _, CmpOperandRef as _, CmpTextEq as _, CmpTextOrd as _, CmpValueEq as _, CmpValueOrd as _};
    pub use crate::concat::{
        PlusAdd as _, PlusAssignAdd as _, PlusAssignConcat as _, PlusConcat as _, SwiftConcat as _,
        SwiftConcatAssign as _,
    };
    pub use crate::describe::{
        DebugDescribeContainer as _, DebugDescribeDebug as _, DebugDescribeDisplay as _, DebugDescribeSwift as _, Describe,
        DescribeContainer as _, DescribeDebug, DescribeDisplay, DescribeSwift, StringInitChars as _, StringInitDebug as _,
        StringInitDisplay as _, StringInitSwift as _, SwiftDescription as _,
    };
    pub use crate::errors::{CatchDyn as _, CatchSame as _, ErrorCastClone as _, ErrorCastRef as _};
    pub use crate::dictionary::{
        SwiftDictionary as _, SwiftDictionaryGrouping as _, SwiftDictionaryInit as _, SwiftDictionaryMerge as _,
    };
    pub use crate::functions::{_isDebugAssertConfiguration, _trap, abs};
    pub use crate::numeric::{
        FloatingPointRoundingRule, FloatingPointSign, SwiftAbs as _, SwiftFloatInit as _, SwiftIntegerInit as _,
        SwiftStringRadix as _, SwiftWrapping as _,
    };
    pub use crate::hasher::SwiftHashValue as _;
    pub use crate::optional::{SwiftOptional as _, SwiftResult as _};
    pub use crate::promote::{PromoteOptional as _, PromoteValue as _};
    pub use crate::random::{
        RandomNumberGenerator as _, SwiftBoolRandom as _, SwiftRandomElements as _, SwiftRandomIn as _, SwiftShuffle as _,
    };
    pub use crate::unref::{OwnedKeep as _, OwnedRef as _, UnrefCopy as _, UnrefKeep as _};
    pub use crate::slice::SwiftSliceOps as _;
    pub use crate::sequence::{
        SwiftCollection as _, SwiftIteratorSequence as _, SwiftJoinedArrays as _, SwiftRangeLower as _,
        SwiftRangeClamp as _, SwiftRangeOverlaps as _, SwiftRangeUpper as _, SwiftSequence as _, EnumeratingSeq as _, EnumeratingOnce as _, LentRef as _, LentValue as _,
    };
    pub use crate::lazy::{SwiftLazy as _, repeatElement___count, sequence__first_, sequence__first_next};
    pub use crate::set::{SwiftOptionSet as _, SwiftSet as _};
    pub use crate::string::{
        ForInObject as _, ForInSeq as _, ForInText as _, SwiftJoined as _, SwiftString as _, SwiftStringDecoding as _,
        SwiftStringIndex as _, SwiftStringMut as _, UTF16, UTF32, UTF8,
    };
    pub use crate::subscript::{
        Subscript as _, SubscriptDefault as _, SubscriptGet as _, SubscriptSet as _,
    };
    pub use crate::tuple::SwiftPair as _;
}

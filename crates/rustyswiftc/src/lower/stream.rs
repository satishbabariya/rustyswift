//! `AsyncStream` / `AsyncThrowingStream` and checked continuations (`docs/DESIGN.md`,
//! "Concurrency" §1.6). They lower to `::rustyswift_rt::task` (`task/stream.rs`). Calls on them are
//! recognized by the Swift type the lowering gives these values, as task groups are:
//! `AsyncStream<T>`, `AsyncStream<T>.Continuation`, `AsyncStream<T>.Iterator` (and the
//! `Throwing` forms), `CheckedContinuation<T, E>`.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// Which value of a stream a Swift type names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StreamPart {
    Stream,
    Continuation,
    Iterator,
    /// `AsyncStream<T>.Continuation.YieldResult`, what `yield` returns
    YieldResult,
    /// `AsyncStream<T>.Continuation.Termination`, what `onTermination` is called with
    Termination,
    /// `AsyncStream<T>.Continuation.BufferingPolicy`
    Policy,
}

fn seg(n: &str, g: Vec<Type>) -> PathSegment {
    PathSegment { name: Ident { name: n.into(), span: Span::DUMMY }, generic_args: g }
}

fn path_ty(segs: Vec<PathSegment>) -> Type {
    Type { kind: TypeKind::Path(segs), span: Span::DUMMY }
}

fn stream_name(throwing: bool) -> &'static str {
    if throwing { "AsyncThrowingStream" } else { "AsyncStream" }
}

/// The Swift type of a stream part: `AsyncStream<T>`, `AsyncStream<T>.Continuation`, …
fn stream_ty(part: StreamPart, throwing: bool, elem: Option<Type>) -> Type {
    let mut ga = vec![elem.unwrap_or_else(super::tyenv::infer_ty)];
    if throwing {
        ga.push(crate::index::named_type("Error"));
    }
    let mut segs = vec![seg(stream_name(throwing), ga)];
    match part {
        StreamPart::Stream => {}
        StreamPart::Continuation => segs.push(seg("Continuation", vec![])),
        StreamPart::Iterator => segs.push(seg("Iterator", vec![])),
        StreamPart::YieldResult | StreamPart::Termination | StreamPart::Policy => {
            segs.push(seg("Continuation", vec![]));
            segs.push(seg(continuation_member(part), vec![]));
        }
    }
    path_ty(segs)
}

/// `AsyncStream<Int>` / `AsyncThrowingStream<Int, any Error>`, as Swift spells it in diagnostics.
fn stream_type_name(throwing: bool, elem: Option<&Type>) -> String {
    let e = elem.map_or("_".to_string(), super::globals::type_source);
    if throwing { format!("AsyncThrowingStream<{e}, any Error>") } else { format!("AsyncStream<{e}>") }
}

fn continuation_member(part: StreamPart) -> &'static str {
    match part {
        StreamPart::YieldResult => "YieldResult",
        StreamPart::Termination => "Termination",
        _ => "BufferingPolicy",
    }
}

/// The marker `expect_enum` gives a stream's enum, for `resolve_case_target`.
pub const YIELD_RESULT: &str = "$YieldResult";
pub const TERMINATION: &str = "$Termination";
pub const THROWING_TERMINATION: &str = "$ThrowingTermination";
pub const POLICY: &str = "$BufferingPolicy";

/// The runtime variant of a case of a stream's enum (by its `expect_enum` marker): the path and
/// whether it has a payload.
pub fn stream_case(marker: &str, case: &str) -> Option<(&'static [&'static str], bool)> {
    Some(match (marker, case) {
        (YIELD_RESULT, "enqueued") => (&["rustyswift_rt", "task", "YieldResult", "enqueued"], true),
        (YIELD_RESULT, "dropped") => (&["rustyswift_rt", "task", "YieldResult", "dropped"], true),
        (YIELD_RESULT, "terminated") => (&["rustyswift_rt", "task", "YieldResult", "terminated"], false),
        (TERMINATION, "finished") => (&["rustyswift_rt", "task", "Termination", "finished"], false),
        (TERMINATION, "cancelled") => (&["rustyswift_rt", "task", "Termination", "cancelled"], false),
        (THROWING_TERMINATION, "finished") => (&["rustyswift_rt", "task", "ThrowingTermination", "finished"], true),
        (THROWING_TERMINATION, "cancelled") => (&["rustyswift_rt", "task", "ThrowingTermination", "cancelled"], false),
        (POLICY, "unbounded") => (&["rustyswift_rt", "task", "BufferingPolicy", "unbounded"], false),
        (POLICY, "bufferingOldest") => (&["rustyswift_rt", "task", "BufferingPolicy", "bufferingOldest"], true),
        (POLICY, "bufferingNewest") => (&["rustyswift_rt", "task", "BufferingPolicy", "bufferingNewest"], true),
        _ => return None,
    })
}

fn checked_ty(throwing: bool) -> Type {
    let err = if throwing { "Error" } else { "Never" };
    path_ty(vec![seg("CheckedContinuation", vec![super::tyenv::infer_ty(), crate::index::named_type(err)])])
}

fn is_never(t: Option<&Type>) -> bool {
    matches!(t.map(|t| &t.kind), Some(TypeKind::Path(s)) if s.len() == 1 && s[0].name.name == "Never")
}

/// `Int.self` → `Int`
fn type_arg(e: &Expr) -> Option<Type> {
    match &e.kind {
        ExprKind::Member(b, n) if n.name == "self" => super::expr::type_of_type_expr(b),
        _ => None,
    }
}

/// The type rustyswift gives what an `AsyncSequence` operator returns (`s.map { … }`; Swift's
/// `AsyncMapSequence<Base, T>` & co.): `AsyncOps<T>`, or `AsyncThrowingOps<T>` over a sequence
/// whose iterator throws. They lower to `::rustyswift_rt::task::ops` and behave as a stream
/// does here (`makeAsyncIterator`, `next`, `for await`).
const OPS: &str = "AsyncOps";
const THROWING_OPS: &str = "AsyncThrowingOps";

fn is_ops(n: &str) -> bool {
    n == OPS || n == THROWING_OPS
}

fn ops_ty(throwing: bool, elem: Option<Type>) -> Type {
    path_ty(vec![seg(if throwing { THROWING_OPS } else { OPS }, vec![elem.unwrap_or_else(super::tyenv::infer_ty)])])
}

/// An `AsyncSequence` operator or reduction rustyswift has, by name and argument labels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum AsyncOp {
    Map,
    Filter,
    CompactMap,
    Prefix,
    DropFirst,
    PrefixWhile,
    DropWhile,
    Reduce,
    ReduceInto,
    FirstWhere,
    Contains,
    ContainsWhere,
    AllSatisfy,
    Min,
    Max,
}

fn async_op(name: &str, args: &[Arg]) -> Option<AsyncOp> {
    let labels: Vec<Option<&str>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())).collect();
    let closure = |i: usize| matches!(args.get(i).map(|a| &a.value.kind), Some(ExprKind::Closure(_)));
    Some(match (name, labels.as_slice()) {
        ("map", [None]) => AsyncOp::Map,
        ("filter", [None]) => AsyncOp::Filter,
        ("compactMap", [None]) => AsyncOp::CompactMap,
        ("prefix", [None]) if !closure(0) => AsyncOp::Prefix,
        // (a trailing closure takes the `while:` / `where:` parameter)
        ("prefix", [Some("while")] | [None]) => AsyncOp::PrefixWhile,
        ("dropFirst", [] | [None]) => AsyncOp::DropFirst,
        ("drop", [Some("while")] | [None]) => AsyncOp::DropWhile,
        ("reduce", [None, None]) => AsyncOp::Reduce,
        ("reduce", [Some("into"), None]) => AsyncOp::ReduceInto,
        ("first", [Some("where")]) => AsyncOp::FirstWhere,
        ("first", [None]) if closure(0) => AsyncOp::FirstWhere,
        ("contains", [None]) if !closure(0) => AsyncOp::Contains,
        ("contains", [Some("where")] | [None]) => AsyncOp::ContainsWhere,
        ("allSatisfy", [None]) => AsyncOp::AllSatisfy,
        ("min", []) => AsyncOp::Min,
        ("max", []) => AsyncOp::Max,
        _ => return None,
    })
}

const STREAM_METHODS: &str = "(rustyswift has `yield`, `finish`, `finish(throwing:)` on a continuation, `makeAsyncIterator` on a stream, `next` on an iterator)";

impl<'a> Lcx<'a> {
    fn stream_free(&self, name: &str) -> bool {
        !self.ix.types.contains(name)
    }

    /// `(part, throwing, element type)` of a stream type, when `t` is one.
    pub fn stream_part(&self, t: &Type) -> Option<(StreamPart, bool, Option<Type>)> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let first = segs.first()?;
        let throwing = match first.name.name.as_str() {
            "AsyncStream" | OPS => false,
            "AsyncThrowingStream" | THROWING_OPS => true,
            _ => return None,
        };
        if !self.stream_free(&first.name.name) {
            return None;
        }
        let elem = first.generic_args.first().filter(|t| !matches!(t.kind, TypeKind::Infer)).cloned();
        // an operator's sequence has no continuation
        if is_ops(&first.name.name) && segs.len() > 2 {
            return None;
        }
        let part = match (segs.get(1).map(|s| s.name.name.as_str()), segs.get(2).map(|s| s.name.name.as_str())) {
            (None, _) => StreamPart::Stream,
            (Some("Continuation"), None) => StreamPart::Continuation,
            (Some("Iterator" | "AsyncIterator"), None) => StreamPart::Iterator,
            (Some("Continuation"), Some("YieldResult")) if segs.len() == 3 => StreamPart::YieldResult,
            (Some("Continuation"), Some("Termination")) if segs.len() == 3 => StreamPart::Termination,
            (Some("Continuation"), Some("BufferingPolicy")) if segs.len() == 3 => StreamPart::Policy,
            _ => return None,
        };
        Some((part, throwing, elem))
    }

    /// A generic async sequence or iterator: `S` with `S: AsyncSequence` (`Stream`), `S.AsyncIterator`
    /// or `I: AsyncIteratorProtocol` (`Iterator`), `some AsyncSequence`; with the element type
    /// (`S.Element`) when it can be named. Its iterator's `next()` always throws (a generic
    /// sequence may throw, as in Swift 5).
    pub fn generic_async_part(&self, t: &Type) -> Option<(StreamPart, Option<Type>)> {
        let protos = |n: &str| if self.is_generic_name(n) { self.generic_protocols(n) } else { vec![] };
        let elem = |n: &str| Some(path_ty(vec![seg(n, vec![]), seg("Element", vec![])]));
        match &t.kind {
            TypeKind::Path(segs) => match segs.as_slice() {
                [s] if s.generic_args.is_empty() => {
                    let ps = protos(&s.name.name);
                    if ps.iter().any(|p| p == "AsyncSequence") {
                        Some((StreamPart::Stream, elem(&s.name.name)))
                    } else if ps.iter().any(|p| p == "AsyncIteratorProtocol") {
                        Some((StreamPart::Iterator, elem(&s.name.name)))
                    } else {
                        None
                    }
                }
                [s, i] if s.generic_args.is_empty() && i.name.name == "AsyncIterator" && protos(&s.name.name).iter().any(|p| p == "AsyncSequence") => {
                    Some((StreamPart::Iterator, elem(&s.name.name)))
                }
                _ => None,
            },
            TypeKind::Some(ps) if ps.iter().any(|p| crate::index::type_head_name(p).as_deref() == Some("AsyncSequence")) => Some((StreamPart::Stream, None)),
            // the iterator of a `some AsyncSequence`
            TypeKind::Some(ps) if ps.iter().any(|p| crate::index::type_head_name(p).as_deref() == Some("AsyncIteratorProtocol")) => Some((StreamPart::Iterator, None)),
            _ => None,
        }
    }

    /// The payload type of a case of a stream's enum: `.enqueued(remaining: Int)`,
    /// `.dropped(T)`, a throwing stream's `.finished(Error?)`.
    pub fn stream_case_payload(&self, t: &Type, case: &str) -> Option<Type> {
        let (part, throwing, elem) = self.stream_part(&self.norm_cow(t))?;
        match (part, case) {
            (StreamPart::YieldResult, "enqueued") => Some(crate::index::named_type("Int")),
            (StreamPart::YieldResult, "dropped") => elem,
            (StreamPart::Termination, "finished") if throwing => Some(Type { kind: TypeKind::Optional(Box::new(crate::index::named_type("Error"))), span: Span::DUMMY }),
            (StreamPart::Policy, "bufferingOldest" | "bufferingNewest") => Some(crate::index::named_type("Int")),
            _ => None,
        }
    }

    /// `Some(throwing)` when `t` is `CheckedContinuation<T, E>` / `UnsafeContinuation<T, E>`.
    pub fn checked_part(&self, t: &Type) -> Option<bool> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [s] = segs.as_slice() else { return None };
        if !matches!(s.name.name.as_str(), "CheckedContinuation" | "UnsafeContinuation") || !self.stream_free(&s.name.name) {
            return None;
        }
        Some(!is_never(s.generic_args.get(1)))
    }

    /// The Rust type of a stream or continuation type, for annotations.
    pub fn stream_rust_ty(&mut self, t: &Type, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        if let Some(throwing) = self.checked_part(t) {
            let TypeKind::Path(segs) = &t.kind else { return None };
            let v = match segs[0].generic_args.first() {
                Some(v) => self.ty(v, super::ty::TyPos::Other),
                None => self.rb.ty_infer(sp),
            };
            let v = if throwing {
                let e = self.any_error_ty(sp);
                self.rb.ty_global_generic(&["std", "result", "Result"], thin_vec![v, e], sp)
            } else {
                v
            };
            return Some(self.rb.ty_global_generic(&["rustyswift_rt", "task", "CheckedContinuation"], thin_vec![v], sp));
        }
        let (part, throwing, elem) = self.stream_part(t)?;
        let e = match &elem {
            Some(e) => self.ty(e, super::ty::TyPos::Other),
            None => self.rb.ty_infer(sp),
        };
        if let TypeKind::Path(segs) = &t.kind
            && is_ops(&segs[0].name.name)
        {
            let m = if throwing { "throwing" } else { "plain" };
            let name = match (part, throwing) {
                (StreamPart::Iterator, false) => "AsyncOpsIterator",
                (StreamPart::Iterator, true) => "AsyncThrowingOpsIterator",
                (_, false) => "AsyncOps",
                (_, true) => "AsyncThrowingOps",
            };
            return Some(self.rb.ty_global_generic(&["rustyswift_rt", "task", "ops", m, name], thin_vec![e], sp));
        }
        let name = match (part, throwing) {
            (StreamPart::Stream, _) => stream_name(throwing),
            // threaded mode: an `AsyncThrowingStream`'s continuation has its own (`Rc`) type, so
            // that an `AsyncStream`'s can be `Send` (`task/stream.rs`)
            (StreamPart::Continuation, true) if self.threads.is_some() => "ThrowingContinuation",
            (StreamPart::Continuation, _) => "Continuation",
            (StreamPart::Iterator, false) => "AsyncStreamIterator",
            (StreamPart::Iterator, true) => "AsyncThrowingStreamIterator",
            (StreamPart::YieldResult, _) => "YieldResult",
            (StreamPart::Termination, false) => return Some(self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "task", "Termination"], sp))),
            (StreamPart::Termination, true) => return Some(self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "task", "ThrowingTermination"], sp))),
            (StreamPart::Policy, _) => return Some(self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "task", "BufferingPolicy"], sp))),
        };
        Some(self.rb.ty_global_generic(&["rustyswift_rt", "task", name], thin_vec![e], sp))
    }

    /// `(throwing, element)` of a stream construction: `AsyncStream<Int> { … }`,
    /// `AsyncStream(Int.self) { … }`.
    fn stream_ctor(&self, callee: &Expr, args: &[Arg]) -> Option<(bool, Option<Type>)> {
        let ExprKind::Ident(id, gargs) = &callee.kind else { return None };
        let throwing = match id.name.as_str() {
            "AsyncStream" => false,
            "AsyncThrowingStream" => true,
            _ => return None,
        };
        if !self.stream_free(&id.name) || !matches!(args.last().map(|a| &a.value.kind), Some(ExprKind::Closure(_))) {
            return None;
        }
        let elem = gargs.first().cloned().or_else(|| args.first().filter(|a| a.label.is_none()).and_then(|a| type_arg(&a.value)));
        Some((throwing, elem))
    }

    /// `AsyncStream.makeStream(of: Int.self)` / `AsyncStream<Int>.makeStream()`
    fn make_stream(&self, callee: &Expr, args: &[Arg]) -> Option<(bool, Option<Type>)> {
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        let ExprKind::Ident(id, gargs) = &b.kind else { return None };
        let throwing = match id.name.as_str() {
            "AsyncStream" => false,
            "AsyncThrowingStream" => true,
            _ => return None,
        };
        if n.name != "makeStream" || !self.stream_free(&id.name) {
            return None;
        }
        let elem = gargs.first().cloned().or_else(|| args.iter().find(|a| a.label.as_ref().is_some_and(|l| l.name == "of")).and_then(|a| type_arg(&a.value)));
        Some((throwing, elem))
    }

    /// `Some(throwing)` for `withCheckedContinuation` and its relatives.
    fn continuation_fn(&self, callee: &Expr) -> Option<bool> {
        let ExprKind::Ident(id, _) = &callee.kind else { return None };
        let throwing = match id.name.as_str() {
            "withCheckedContinuation" | "withUnsafeContinuation" => false,
            "withCheckedThrowingContinuation" | "withUnsafeThrowingContinuation" => true,
            _ => return None,
        };
        (!self.ix.funcs.contains_key(&id.name)).then_some(throwing)
    }

    /// The Swift type of a stream expression, for `type_of`.
    pub fn stream_expr_type(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let Some((throwing, elem)) = self.stream_ctor(callee, args) {
            return Some(stream_ty(StreamPart::Stream, throwing, elem));
        }
        if let Some((throwing, elem)) = self.make_stream(callee, args) {
            let s = stream_ty(StreamPart::Stream, throwing, elem.clone());
            let c = stream_ty(StreamPart::Continuation, throwing, elem);
            return Some(Type { kind: TypeKind::Tuple(vec![s, c], vec![Some("stream".into()), Some("continuation".into())]), span: Span::DUMMY });
        }
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        let bt = self.type_of(b)?;
        if let Some(op) = async_op(&n.name, args)
            && let Some((throwing, elem)) = self.async_seq(&bt)
        {
            return self.async_op_type(op, throwing, elem, args);
        }
        if let Some((part, elem)) = self.generic_async_part(&bt) {
            return match (part, n.name.as_str()) {
                (StreamPart::Stream, "makeAsyncIterator") => Some(match &bt.kind {
                    TypeKind::Path(segs) => path_ty(vec![segs[0].clone(), seg("AsyncIterator", vec![])]),
                    _ => Type { kind: TypeKind::Some(vec![path_ty(vec![seg("AsyncIteratorProtocol", vec![])])]), span: Span::DUMMY },
                }),
                (StreamPart::Iterator, "next") => Some(Type { kind: TypeKind::Optional(Box::new(elem.unwrap_or_else(super::tyenv::infer_ty))), span: Span::DUMMY }),
                _ => None,
            };
        }
        let (part, throwing, elem) = self.stream_part(&bt)?;
        match (part, n.name.as_str()) {
            (StreamPart::Stream, "makeAsyncIterator") => Some(stream_ty(StreamPart::Iterator, throwing, elem)),
            (StreamPart::Continuation, "yield") => Some(stream_ty(StreamPart::YieldResult, throwing, elem)),
            (StreamPart::Iterator, "next") => Some(Type { kind: TypeKind::Optional(Box::new(elem?)), span: Span::DUMMY }),
            _ => None,
        }
    }

    /// Does this call throw (`try await it.next()` on a throwing stream, a throwing continuation)?
    pub fn stream_call_throws(&self, e: &Expr) -> bool {
        let ExprKind::Call(callee, args) = &e.kind else { return false };
        if let Some(t) = self.continuation_fn(callee) {
            return t;
        }
        if let Some(throwing) = self.async_reduction(callee, args) {
            return throwing;
        }
        matches!(&callee.kind, ExprKind::Member(b, n) if n.name == "next"
            && self.type_of(b).is_some_and(|t| {
                self.stream_part(&t).is_some_and(|(p, t, _)| p == StreamPart::Iterator && t)
                    || self.generic_async_part(&t).is_some_and(|(p, _)| p == StreamPart::Iterator)
            }))
    }

    /// Calls on streams and continuations.
    pub fn stream_call(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        if let Some((throwing, elem)) = self.stream_ctor(callee, args) {
            let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else { return None };
            if c.params.as_ref().is_none_or(|p| p.len() != 1) {
                self.err(c.body.span, "a stream's body takes its continuation: `{ continuation in … }`");
                return Some(self.rb.err_expr(sp));
            }
            let policy = self.policy_arg(callee, &args[..args.len() - 1], &["", "bufferingPolicy"], &stream_type_name(throwing, elem.as_ref()));
            self.closure_param_hint = vec![Some(stream_ty(StreamPart::Continuation, throwing, elem.clone()))];
            let clo = self.closure(c, None, false, sp);
            return Some(match policy {
                Some(p) => {
                    let f = self.stream_path(throwing, elem.as_ref(), "with_policy", sp);
                    self.rb.call(f, thin_vec![p, clo], sp)
                }
                None => {
                    let f = self.stream_path(throwing, elem.as_ref(), "new", sp);
                    self.rb.call(f, thin_vec![clo], sp)
                }
            });
        }
        if let Some((throwing, elem)) = self.make_stream(callee, args) {
            return Some(match self.policy_arg(callee, args, &["of", "throwing", "bufferingPolicy"], &stream_type_name(throwing, elem.as_ref())) {
                Some(p) => {
                    let f = self.stream_path(throwing, elem.as_ref(), "make_stream_with_policy", sp);
                    self.rb.call(f, thin_vec![p], sp)
                }
                None => {
                    let f = self.stream_path(throwing, elem.as_ref(), "makeStream", sp);
                    self.rb.call(f, ThinVec::new(), sp)
                }
            });
        }
        if let Some(throwing) = self.continuation_fn(callee) {
            let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else {
                self.err(callee.span, "the continuation's body is a trailing closure: `{ continuation in … }`");
                return Some(self.rb.err_expr(sp));
            };
            if c.params.as_ref().is_none_or(|p| p.len() != 1) {
                self.err(c.body.span, "the body takes the continuation: `{ continuation in … }`");
                return Some(self.rb.err_expr(sp));
            }
            self.closure_param_hint = vec![Some(checked_ty(throwing))];
            let clo = self.closure(c, None, false, sp);
            let f = if throwing { "with_checked_throwing_continuation" } else { "with_checked_continuation" };
            let call = self.rb.call_global(&["rustyswift_rt", "task", f], thin_vec![clo], sp);
            let call = self.awaited(call, true, sp);
            return Some(self.stream_try(call, throwing, sp));
        }
        let ExprKind::Member(base, name) = &callee.kind else { return None };
        let bt = self.type_of(base)?;
        let nsp = self.sp(name.span);
        if let Some(throwing) = self.checked_part(&bt) {
            return Some(self.resume_call(base, name, args, throwing, sp));
        }
        if let Some(op) = async_op(&name.name, args)
            && let Some((throwing, elem)) = self.async_seq(&bt)
        {
            return Some(self.async_op_call(op, base, args, throwing, elem, sp));
        }
        // `s.makeAsyncIterator()` / `try await it.next()` through the runtime traits
        if let Some((part, _)) = self.generic_async_part(&bt) {
            return match (part, name.name.as_str(), args.len()) {
                (StreamPart::Stream, "makeAsyncIterator", 0) => {
                    let b = self.expr(base);
                    Some(self.rb.method(b, "makeAsyncIterator", nsp, ThinVec::new(), sp))
                }
                (StreamPart::Iterator, "next", 0) => {
                    let b = self.expr(base);
                    let c = self.rb.method(b, "next", nsp, ThinVec::new(), sp);
                    let c = self.awaited(c, true, sp);
                    Some(self.stream_try(c, true, sp))
                }
                _ => None,
            };
        }
        let (part, throwing, elem) = self.stream_part(&bt)?;
        let label = |i: usize| args.get(i).and_then(|a| a.label.as_ref()).map(|l| l.name.as_str());
        let v = match (part, name.name.as_str(), args.len()) {
            (StreamPart::Continuation, "yield", 1) if label(0).is_none() => {
                let b = self.expr(base);
                let a = self.expr_expect(&args[0].value, elem.as_ref());
                self.rb.method(b, "yield", nsp, thin_vec![a], sp)
            }
            (StreamPart::Continuation, "finish", 0) => {
                let b = self.expr(base);
                self.rb.method(b, "finish", nsp, ThinVec::new(), sp)
            }
            (StreamPart::Continuation, "finish", 1) if label(0) == Some("throwing") && throwing => {
                let b = self.expr(base);
                let e = self.expr(&args[0].value);
                let e = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![e], sp);
                self.rb.method(b, "finish_throwing", nsp, thin_vec![e], sp)
            }
            (StreamPart::Stream, "makeAsyncIterator", 0) => {
                let b = self.expr(base);
                self.rb.method(b, "makeAsyncIterator", nsp, ThinVec::new(), sp)
            }
            (StreamPart::Iterator, "next", 0) => {
                let b = self.expr(base);
                let c = self.rb.method(b, "next", nsp, ThinVec::new(), sp);
                let c = self.awaited(c, true, sp);
                self.stream_try(c, throwing, sp)
            }
            _ => {
                self.err(name.span, format!("`{}` is not supported on an async stream {STREAM_METHODS}", name.name));
                self.rb.err_expr(sp)
            }
        };
        Some(v)
    }

    /// The `bufferingPolicy:` argument of a stream's construction, lowered; other arguments
    /// must have one of the `allowed` labels (`""`: none).
    fn policy_arg(&mut self, callee: &Expr, args: &[Arg], allowed: &[&str], stream: &str) -> Option<Box<r::Expr>> {
        let mut policy = None;
        for a in args {
            let label = a.label.as_ref().map_or("", |l| l.name.as_str());
            if label == "bufferingPolicy" {
                policy = Some(self.policy_expr(&a.value, stream));
            } else if !allowed.contains(&label) {
                self.err(a.value.span, format!("extraneous argument label '{label}:' in call"));
            }
        }
        if policy.is_none() && args.iter().filter(|a| a.label.is_none()).count() > 1 {
            self.err(callee.span, "a stream takes its element type and then `bufferingPolicy:`");
        }
        policy
    }

    /// `.unbounded`, `.bufferingOldest(n)`, `.bufferingNewest(n)`
    fn policy_expr(&mut self, e: &Expr, stream: &str) -> Box<r::Expr> {
        let sp = self.sp(e.span);
        let (name, arg) = match &e.kind {
            ExprKind::ImplicitMember(n) => (n, None),
            ExprKind::Call(c, a) if matches!(&c.kind, ExprKind::ImplicitMember(_)) && a.len() == 1 && a[0].label.is_none() => {
                let ExprKind::ImplicitMember(n) = &c.kind else { unreachable!() };
                (n, Some(&a[0].value))
            }
            _ => {
                self.err_with_note(e.span, "a buffering policy that is not written in the call is not supported yet", "write it in the call: `.unbounded`, `.bufferingOldest(n)` or `.bufferingNewest(n)`");
                return self.rb.err_expr(sp);
            }
        };
        match (name.name.as_str(), arg) {
            ("unbounded", None) => self.rb.expr_global(&["rustyswift_rt", "task", "BufferingPolicy", "unbounded"], sp),
            (n @ ("bufferingOldest" | "bufferingNewest"), Some(a)) => {
                let f = self.rb.expr_global(&["rustyswift_rt", "task", "BufferingPolicy", n], sp);
                let v = self.expr_expect(a, Some(&crate::index::named_type("Int")));
                self.rb.call(f, thin_vec![v], sp)
            }
            _ => {
                let known = matches!(name.name.as_str(), "unbounded" | "bufferingOldest" | "bufferingNewest");
                let msg = if known {
                    format!("`.{}` takes {}", name.name, if name.name == "unbounded" { "no argument" } else { "the buffer's limit: `.bufferingOldest(n)`" })
                } else {
                    format!("type '{stream}.Continuation.BufferingPolicy' has no member '{}'", name.name)
                };
                self.err(e.span, msg);
                self.rb.err_expr(sp)
            }
        }
    }

    /// `continuation.onTermination = { termination in … }` / `= nil`
    pub fn stream_assign(&mut self, l: &Expr, rhs: &Expr, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let ExprKind::Member(base, name) = &l.kind else { return None };
        if name.name != "onTermination" {
            return None;
        }
        let (StreamPart::Continuation, throwing, elem) = self.stream_part(&self.type_of(base)?)? else { return None };
        let nsp = self.sp(name.span);
        let b = self.expr(base);
        if matches!(rhs.kind, ExprKind::Nil) {
            return Some(self.rb.method(b, "clear_on_termination", nsp, ThinVec::new(), sp));
        }
        let handler = format!("@Sendable ({}.Continuation.Termination) -> Void", stream_type_name(throwing, elem.as_ref()));
        let ExprKind::Closure(c) = &rhs.kind else {
            match self.type_of(rhs).filter(|t| !matches!(t.kind, TypeKind::Infer | TypeKind::Function { .. })) {
                Some(t) => self.err(rhs.span, format!("cannot assign value of type '{}' to type '{handler}'", super::globals::type_source(&t))),
                None => self.err(rhs.span, "`onTermination` is set to a closure literal (`{ termination in … }`) or `nil` (a stored closure is not supported yet)"),
            }
            return Some(self.rb.err_expr(sp));
        };
        if let Some(n) = c.params.as_ref().map(|p| p.len()).filter(|n| *n != 1) {
            self.err(c.body.span, format!("contextual closure type '{handler}' expects 1 argument, but {n} were used in closure body"));
            return Some(self.rb.err_expr(sp));
        }
        self.closure_param_hint = vec![Some(stream_ty(StreamPart::Termination, throwing, elem))];
        let clo = self.closure(c, None, false, sp);
        let f = if throwing { "set_on_termination_throwing" } else { "set_on_termination" };
        Some(self.rb.method(b, f, nsp, thin_vec![clo], sp))
    }

    /// `continuation.resume(returning: v)` / `resume()` / `resume(throwing: e)`
    fn resume_call(&mut self, base: &Expr, name: &Ident, args: &[Arg], throwing: bool, sp: rustc_span::Span) -> Box<r::Expr> {
        let nsp = self.sp(name.span);
        let label = args.first().and_then(|a| a.label.as_ref()).map(|l| l.name.as_str());
        let ok = if throwing { "resume_ok" } else { "resume_returning" };
        match (name.name.as_str(), args.len(), label) {
            ("resume", 0, _) => {
                let b = self.expr(base);
                let unit = self.rb.unit(sp);
                self.rb.method(b, ok, nsp, thin_vec![unit], sp)
            }
            ("resume", 1, Some("returning")) => {
                let b = self.expr(base);
                let v = self.expr(&args[0].value);
                self.rb.method(b, ok, nsp, thin_vec![v], sp)
            }
            ("resume", 1, Some("throwing")) if throwing => {
                let b = self.expr(base);
                let e = self.expr(&args[0].value);
                let e = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![e], sp);
                self.rb.method(b, "resume_throwing", nsp, thin_vec![e], sp)
            }
            _ => {
                self.err(name.span, "a continuation is resumed with `resume(returning:)`, `resume()` or `resume(throwing:)` (`resume(with:)` is not supported)");
                self.rb.err_expr(sp)
            }
        }
    }

    /// `::rustyswift_rt::task::AsyncStream::<T>::f`
    fn stream_path(&mut self, throwing: bool, elem: Option<&Type>, f: &str, sp: rustc_span::Span) -> Box<r::Expr> {
        let mut path = self.rb.global_path(&["rustyswift_rt", "task", stream_name(throwing), f], sp);
        if let Some(e) = elem {
            let t = self.ty(e, super::ty::TyPos::Other);
            let n = path.segments.len();
            path.segments[n - 2] = self.rb.segment(stream_name(throwing), sp, Some(thin_vec![t]));
        }
        self.rb.expr_path(path)
    }

    /// The `try` of a throwing stream operation, when the enclosing `try` targets each call.
    fn stream_try(&mut self, v: Box<r::Expr>, throws: bool, sp: rustc_span::Span) -> Box<r::Expr> {
        if throws && self.fns.last().is_some_and(|f| f.known_try > 0) { self.apply_try_inner(v, sp) } else { v }
    }
}

impl AsyncOp {
    /// Does it read the sequence to the end (or to an answer), rather than return a sequence?
    fn is_reduction(self) -> bool {
        !matches!(self, AsyncOp::Map | AsyncOp::Filter | AsyncOp::CompactMap | AsyncOp::Prefix | AsyncOp::DropFirst | AsyncOp::PrefixWhile | AsyncOp::DropWhile)
    }

    fn rt_name(self) -> &'static str {
        match self {
            AsyncOp::Map => "map",
            AsyncOp::Filter => "filter",
            AsyncOp::CompactMap => "compactMap",
            AsyncOp::Prefix => "prefix",
            AsyncOp::DropFirst => "dropFirst",
            AsyncOp::PrefixWhile => "prefix_while",
            AsyncOp::DropWhile => "drop_while",
            AsyncOp::Reduce => "reduce",
            AsyncOp::ReduceInto => "reduce_into",
            AsyncOp::FirstWhere => "first_where",
            AsyncOp::Contains => "contains",
            AsyncOp::ContainsWhere => "contains_where",
            AsyncOp::AllSatisfy => "all_satisfy",
            AsyncOp::Min | AsyncOp::Max => "extreme",
        }
    }
}

impl<'a> Lcx<'a> {
    /// `(throwing, element)` of a value the `AsyncSequence` operators apply to: a stream, an
    /// operator's sequence, a generic `S: AsyncSequence` (whose iterator may throw), or a type
    /// of the program's with `makeAsyncIterator()` (throwing when its iterator's `next` does).
    fn async_seq(&self, t: &Type) -> Option<(bool, Option<Type>)> {
        let t = self.norm_cow(t);
        if let Some((part, throwing, elem)) = self.stream_part(&t) {
            return (part == StreamPart::Stream).then_some((throwing, elem));
        }
        if let Some((part, elem)) = self.generic_async_part(&t) {
            return (part == StreamPart::Stream).then_some((true, elem));
        }
        let n = crate::index::type_head_name(&t)?;
        if !self.ix.is_local_type(&n) {
            return None;
        }
        let make = self.method_on(&n, "makeAsyncIterator", &[])?;
        let it = crate::index::type_head_name(make.ret.as_ref()?)?;
        let next = [format!("{n}.{it}"), it].iter().find_map(|i| self.method_on(i, "next", &[]))?;
        let elem = match next.ret.as_ref().map(|r| self.norm_ty(r)) {
            Some(Type { kind: TypeKind::Optional(e), .. }) => Some(*e),
            _ => None,
        };
        Some((next.throws, elem))
    }

    /// `Some(throwing)` for a reduction over an async sequence (`await s.reduce(0, +)`): whether
    /// the sequence's iterator throws.
    pub fn async_reduction(&self, callee: &Expr, args: &[Arg]) -> Option<bool> {
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        let op = async_op(&n.name, args)?;
        if !op.is_reduction() {
            return None;
        }
        self.type_of(b).and_then(|t| self.async_seq(&t)).map(|(t, _)| t)
    }

    /// The Swift type of `s.op(args)` on a sequence of `elem`.
    fn async_op_type(&self, op: AsyncOp, throwing: bool, elem: Option<Type>, args: &[Arg]) -> Option<Type> {
        let opt = |t: Type| Type { kind: TypeKind::Optional(Box::new(t)), span: Span::DUMMY };
        let closure_ret = || match (&args.last()?.value.kind, &elem) {
            (ExprKind::Closure(c), Some(e)) => self.closure_result_type(c, std::slice::from_ref(e)),
            _ => None,
        };
        Some(match op {
            AsyncOp::Map => ops_ty(throwing, closure_ret()),
            AsyncOp::CompactMap => ops_ty(throwing, closure_ret().and_then(|r| match self.norm_ty(&r).kind {
                TypeKind::Optional(i) => Some(*i),
                _ => None,
            })),
            AsyncOp::Filter | AsyncOp::Prefix | AsyncOp::DropFirst | AsyncOp::PrefixWhile | AsyncOp::DropWhile => ops_ty(throwing, elem),
            AsyncOp::Reduce | AsyncOp::ReduceInto => self.type_of(&args[0].value).map(|t| self.norm_ty(&t))?,
            AsyncOp::FirstWhere | AsyncOp::Min | AsyncOp::Max => opt(elem?),
            AsyncOp::Contains | AsyncOp::ContainsWhere | AsyncOp::AllSatisfy => crate::index::named_type("Bool"),
        })
    }

    /// `s.map { … }`, `await s.reduce(0, +)`, …: `::rustyswift_rt::task::ops::{plain,throwing}::op(s, …)`.
    fn async_op_call(&mut self, op: AsyncOp, base: &Expr, args: &[Arg], throwing: bool, elem: Option<Type>, sp: rustc_span::Span) -> Box<r::Expr> {
        // Swift's operator closures may be `async`; rustyswift's are not
        if let Some(c) = args.iter().find_map(|a| match &a.value.kind {
            ExprKind::Closure(c) if !super::class::walk_block(&c.body, &mut |e| !matches!(e.kind, ExprKind::Await(_))) => Some(c),
            _ => None,
        }) {
            self.err(c.body.span, "an `AsyncSequence` operator's closure cannot `await` in rustyswift; iterate with `for await` instead");
            return self.rb.err_expr(sp);
        }
        // the sequence is a value: a variable is copied (iterating it again starts over)
        let b = self.expr(base);
        let b = if matches!(base.kind, ExprKind::Ident(..) | ExprKind::Member(..) | ExprKind::SelfValue) {
            let r = self.rb.addr_of(false, b, sp);
            self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp)
        } else {
            b
        };
        let fn_of = |params: Vec<Type>, ret: Type| Type { kind: TypeKind::Function { params, effects: Default::default(), ret: Box::new(ret) }, span: Span::DUMMY };
        let bool_ty = crate::index::named_type("Bool");
        let mut rargs = thin_vec![b];
        let elem_hint = elem.clone();
        // an operator keeps its closure (a `move` closure over copies of what it captures); a
        // reduction calls it before it returns; `reduce(into:)`'s accumulator is `inout`
        let reduction = op.is_reduction();
        let closure = |cx: &mut Self, a: &Arg, params: Vec<Option<Type>>, expected: Option<Type>| {
            let is_closure = matches!(a.value.kind, ExprKind::Closure(_));
            cx.closure_param_hint = params;
            cx.closure_escaping = !reduction && is_closure;
            cx.closure_inout_first = op == AsyncOp::ReduceInto && is_closure;
            let v = cx.expr_unboxed(&a.value, expected.as_ref());
            cx.closure_param_hint = Vec::new();
            cx.closure_escaping = false;
            cx.closure_inout_first = false;
            v
        };
        match op {
            AsyncOp::Map | AsyncOp::CompactMap => {
                let v = closure(self, &args[0], vec![elem_hint.clone()], None);
                rargs.push(v);
            }
            AsyncOp::Filter | AsyncOp::PrefixWhile | AsyncOp::DropWhile | AsyncOp::FirstWhere | AsyncOp::ContainsWhere | AsyncOp::AllSatisfy => {
                let exp = elem_hint.clone().map(|e| fn_of(vec![e], bool_ty.clone()));
                let v = closure(self, &args[0], vec![elem_hint.clone()], exp);
                rargs.push(v);
            }
            AsyncOp::Prefix | AsyncOp::DropFirst => {
                let n = match args.first() {
                    Some(a) => self.expr_expect(&a.value, Some(&crate::index::named_type("Int"))),
                    None => self.expr_expect(&Expr { kind: ExprKind::Int("1".into()), span: base.span }, Some(&crate::index::named_type("Int"))),
                };
                rargs.push(n);
            }
            AsyncOp::Reduce | AsyncOp::ReduceInto => {
                let init_ty = self.type_of(&args[0].value).map(|t| self.norm_ty(&t));
                let init = self.expr_expect(&args[0].value, init_ty.as_ref());
                rargs.push(init);
                let exp = match (&init_ty, &elem_hint) {
                    (Some(r), Some(e)) if op == AsyncOp::Reduce => Some(fn_of(vec![r.clone(), e.clone()], r.clone())),
                    _ => None,
                };
                let v = closure(self, &args[1], vec![init_ty.clone(), elem_hint.clone()], exp);
                rargs.push(v);
            }
            AsyncOp::Contains => {
                let v = self.expr_expect(&args[0].value, elem_hint.as_ref());
                rargs.push(v);
            }
            AsyncOp::Min | AsyncOp::Max => {
                // `true` when the new element `a` replaces the kept one `b`
                let (a, bb) = (self.gensym("a"), self.gensym("b"));
                let (x, y) = if op == AsyncOp::Min { (&a, &bb) } else { (&bb, &a) };
                let lt = self.rb.call_global(&["std", "cmp", "PartialOrd", "lt"], thin_vec![self.rb.expr_ident(x, sp), self.rb.expr_ident(y, sp)], sp);
                let p = |cx: &Self, n: &str| cx.rb.param(cx.rb.pat_ident(n, false, sp), cx.rb.ty_infer(sp), sp);
                rargs.push(self.rb.closure(thin_vec![p(self, &a), p(self, &bb)], None, lt, false, sp));
            }
        }
        let m = if throwing { "throwing" } else { "plain" };
        let call = self.rb.call_global(&["rustyswift_rt", "task", "ops", m, op.rt_name()], rargs, sp);
        if !op.is_reduction() {
            return call;
        }
        let call = self.awaited(call, true, sp);
        self.stream_try(call, throwing, sp)
    }
}

impl<'a> Lcx<'a> {
    /// `impl ::rustyswift_rt::AsyncIteratorProtocol` / `AsyncSequence` for a struct or enum that
    /// declares the conformance, so it can be used where `S: AsyncSequence` is required. Each
    /// forwards to the type's own `next()` / `makeAsyncIterator()` through `Self::f`, which
    /// resolves to the inherent method.
    pub fn async_conformance_impls(&mut self, conformances: &[&Type], members: &[&Item], g: &r::Generics, self_ty: &r::Ty, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut out = vec![];
        let mut out_coll = false;
        let mut out_seq = false;
        let tname = self.self_type_name().unwrap_or_default();
        for c in conformances {
            let Some(cname) = crate::index::type_head_name(c) else { continue };
            if self.ix.protocols.contains_key(&cname) || self.ix.types.contains(&cname) {
                continue;
            }
            if super::is_collection_protocol(&cname) {
                // one set of impls however many of the collection protocols are named
                if !out_coll {
                    out_coll = true;
                    out.extend(self.collection_conformance_impls(conformances, members, g, self_ty, sp));
                }
                continue;
            }
            if matches!(cname.as_str(), "Sequence" | "IteratorProtocol") {
                // a collection is already a sequence (its `IndexingIterator`)
                let coll = conformances.iter().any(|c| crate::index::type_head_name(c).is_some_and(|n| super::is_collection_protocol(&n)));
                if !out_seq && !coll {
                    out_seq = true;
                    out.extend(self.sequence_conformance_impls(conformances, members, g, self_ty, sp));
                }
                continue;
            }
            if !matches!(cname.as_str(), "AsyncSequence" | "AsyncIteratorProtocol" | "RandomNumberGenerator") {
                continue;
            }
            let func = |name: &str| {
                members.iter().find_map(|m| match &m.kind {
                    ItemKind::Func(f) if f.name.name == name && f.params.is_empty() && !m.mods.is_static => Some((*m, f)),
                    _ => None,
                })
            };
            let shown = crate::nested::qualified_name(&tname);
            // `struct Lcg: RandomNumberGenerator { mutating func next() -> UInt64 }`: the runtime's
            // generator trait, so `shuffled(using: &g)` and `Int.random(in:using:)` take it
            if cname == "RandomNumberGenerator" {
                let ok = func("next").is_some_and(|(m, f)| {
                    m.mods.is_mutating && !f.effects.is_async && f.effects.throws.is_none() && f.ret.as_ref().is_some_and(|t| self.is_type_named(t, "UInt64"))
                });
                if !ok {
                    self.err_with_note(c.span, format!("type '{shown}' does not conform to protocol 'RandomNumberGenerator'"), "add `mutating func next() -> UInt64`");
                    continue;
                }
                let src = "impl ::rustyswift_rt::RandomNumberGenerator for __TsSelf { fn next(&mut self) -> u64 { Self::next(self) } }";
                out.extend(self.glue_impl(src, g, self_ty, |_, _| {}, sp));
                continue;
            }
            if cname == "AsyncIteratorProtocol" {
                let Some((_, f)) = func("next").filter(|(_, f)| f.effects.is_async) else {
                    self.err_with_note(c.span, format!("type '{shown}' does not conform to protocol 'AsyncIteratorProtocol'"), "add `mutating func next() async -> Element?`");
                    continue;
                };
                let Some(TypeKind::Optional(elem)) = f.ret.as_ref().map(|t| self.norm_ty(t).kind) else {
                    self.err(f.name.span, "an `AsyncIteratorProtocol`'s `next()` returns an optional (`Element?`)");
                    continue;
                };
                let body = if f.effects.throws.is_some() { "Self::next(self).await.map_err(::std::convert::Into::into)" } else { "::std::result::Result::Ok(Self::next(self).await)" };
                let src = format!(
                    "impl ::rustyswift_rt::AsyncIteratorProtocol for __TsSelf {{ type Element = (); \
                     async fn next(&mut self) -> ::std::result::Result<::std::option::Option<Self::Element>, ::std::boxed::Box<dyn ::std::error::Error>> {{ {body} }} }}"
                );
                let elem = self.ty(&elem, super::ty::TyPos::Other);
                out.extend(self.glue_impl(&src, g, self_ty, |_, ty| **ty = (*elem).clone(), sp));
            } else {
                let Some((m, f)) = func("makeAsyncIterator") else {
                    self.err_with_note(c.span, format!("type '{shown}' does not conform to protocol 'AsyncSequence'"), "add `func makeAsyncIterator() -> AsyncIterator`");
                    continue;
                };
                let Some(ret) = f.ret.clone() else { continue };
                // an iterator of this file that does not declare `AsyncIteratorProtocol` still
                // works with `for await` (checked by shape), so it gets no generic conformance
                let rn = self.norm_cow(&ret);
                if let Some(h) = crate::index::type_head_name(&rn)
                    && self.ix.is_local_type(&h)
                    && !self.ix.conformances.get(&h).is_some_and(|ps| ps.iter().any(|p| p == "AsyncIteratorProtocol"))
                {
                    continue;
                }
                // the trait borrows; a `consuming` or `mutating` method gets a copy
                let arg = if m.mods.is_consuming {
                    "::std::clone::Clone::clone(self)"
                } else if m.mods.is_mutating {
                    "&mut ::std::clone::Clone::clone(self)"
                } else {
                    "self"
                };
                let src = format!(
                    "impl ::rustyswift_rt::AsyncSequence for __TsSelf {{ type Element = <() as ::rustyswift_rt::AsyncIteratorProtocol>::Element; type AsyncIterator = (); \
                     fn makeAsyncIterator(&self) -> Self::AsyncIterator {{ Self::makeAsyncIterator({arg}) }} }}"
                );
                let it = self.ty(&ret, super::ty::TyPos::Other);
                out.extend(self.glue_impl(&src, g, self_ty, |name, ty| match name {
                    "AsyncIterator" => **ty = (*it).clone(),
                    // `<It as AsyncIteratorProtocol>::Element`
                    _ => {
                        if let r::TyKind::Path(Some(q), _) = &mut ty.kind {
                            q.ty = it.clone();
                        }
                    }
                }, sp));
            }
        }
        out
    }
}

impl<'a> Lcx<'a> {
    /// Parse a Rust `impl … for __TsSelf` and give it the type's generics and self type; `assoc`
    /// fills in each associated type (`type Element = …`) by name.
    pub(super) fn glue_impl(&mut self, src: &str, g: &r::Generics, self_ty: &r::Ty, mut assoc: impl FnMut(&str, &mut Box<r::Ty>), sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut items = crate::tokens::parse_items(&self.sess.psess, src, sp);
        for item in items.iter_mut() {
            if let r::ItemKind::Impl(imp) = &mut item.kind {
                imp.generics = g.clone();
                imp.self_ty = Box::new(self_ty.clone());
                for a in imp.items.iter_mut() {
                    if let r::AssocItemKind::Type(t) = &mut a.kind
                        && let Some(ty) = t.ty.as_mut()
                    {
                        assoc(t.ident.name.as_str(), ty);
                    }
                }
            }
        }
        items
    }
}

impl<'a> Lcx<'a> {
    /// `struct Countdown: Sequence { func makeIterator() -> CountdownIterator }` and
    /// `struct CountdownIterator: IteratorProtocol { mutating func next() -> Int? }` (#359):
    ///
    /// - an iterator gets Rust's `Iterator`, forwarding to its `next()`;
    /// - a sequence gets `IntoIterator`, forwarding to its `makeIterator()`, by value and by
    ///   reference (`for x in borrow countdown`), so it passes where `S: Sequence` is required;
    ///   a type that is its own iterator is an `IntoIterator` already;
    /// - a sequence also gets `ToSwiftArray` (`Array(countdown)`, `extension Sequence` members)
    ///   and the runtime's algorithms (`SwiftElements<kind::Custom>`; a type that is its own iterator has
    ///   `SwiftElements<kind::Iter>`, as every cloneable iterator does).
    ///
    /// A class implements them on its storage; the runtime forwards `Rc<C>` for `for`-in, the
    /// algorithms and `Array(_:)`.
    fn sequence_conformance_impls(&mut self, conformances: &[&Type], members: &[&Item], g: &r::Generics, self_ty: &r::Ty, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut out = vec![];
        let tname = self.self_type_name().unwrap_or_default();
        let shown = crate::nested::qualified_name(&tname);
        let is_class = self.ix.classes.contains_key(&tname);
        let span_of = |p: &str| conformances.iter().find(|c| crate::index::type_head_name(c).is_some_and(|n| n == p)).map(|c| c.span);
        let func = |name: &str| {
            members.iter().find_map(|m| match &m.kind {
                ItemKind::Func(f) if f.name.name == name && f.params.is_empty() && !m.mods.is_static && f.generics.params.is_empty() => Some((*m, f)),
                _ => None,
            })
        };
        let is_iterator = span_of("IteratorProtocol").is_some();
        if let Some(cspan) = span_of("IteratorProtocol") {
            let next = func("next").filter(|(_, f)| !f.effects.is_async && f.effects.throws.is_none());
            let elem = next.and_then(|(_, f)| match f.ret.as_ref().map(|t| self.norm_ty(t).kind) {
                Some(TypeKind::Optional(e)) => Some(e),
                _ => None,
            });
            let Some(elem) = elem else {
                self.err_with_note(cspan, format!("type '{shown}' does not conform to protocol 'IteratorProtocol'"), "add `mutating func next() -> Element?`");
                return out;
            };
            let src = "impl ::std::iter::Iterator for __TsSelf { type Item = (); \
                       fn next(&mut self) -> ::std::option::Option<Self::Item> { Self::next(self) } }";
            let elem = self.ty(&elem, super::ty::TyPos::Other);
            out.extend(self.glue_impl(src, g, self_ty, |_, ty| **ty = (*elem).clone(), sp));
            // a class's `next()` reads `&self`, so the object itself can be stepped
            // (`ClassIter`, for `AnyIterator(object)` and a class that is its own iterator)
            if is_class {
                let src = "impl ::rustyswift_rt::SwiftClassIterator for __TsSelf { type Element = (); \
                           fn ts_next(&self) -> ::std::option::Option<Self::Element> { Self::next(self) } }";
                out.extend(self.glue_impl(src, g, self_ty, |_, ty| **ty = (*elem).clone(), sp));
            }
        }
        let Some(cspan) = span_of("Sequence") else { return out };
        // a class that is its own iterator: iterating it steps the object (Swift's reference
        // semantics); its storage's algorithms and `Array(object)` step it through `&self`
        if is_class && is_iterator {
            if func("makeIterator").is_some() {
                self.err(cspan, format!("type '{shown}' is its own iterator; it cannot also have a `makeIterator()`"));
                return out;
            }
            let src = "impl ::rustyswift_rt::SwiftClassSequence for __TsSelf { type Iter = ::rustyswift_rt::ClassIter<Self>; \
                       fn ts_class_iter(this: &::std::rc::Rc<Self>) -> Self::Iter { ::rustyswift_rt::ClassIter(::std::rc::Rc::clone(this)) } } \
                       impl ::rustyswift_rt::sequence::SwiftElements<::rustyswift_rt::sequence::kind::Custom> for __TsSelf { type Element = <Self as ::std::iter::Iterator>::Item; \
                       fn ts_elems(&self) -> impl ::std::iter::Iterator<Item = Self::Element> + '_ { ::std::iter::from_fn(move || ::rustyswift_rt::SwiftClassIterator::ts_next(self)) } } \
                       impl ::rustyswift_rt::sequence::UserSequence for __TsSelf {} \
                       impl ::rustyswift_rt::ToSwiftArray for __TsSelf { type Element = <Self as ::std::iter::Iterator>::Item; \
                       fn ts_to_array(&self) -> ::std::vec::Vec<Self::Element> { ::std::iter::from_fn(|| ::rustyswift_rt::SwiftClassIterator::ts_next(self)).collect() } } \
                       impl ::rustyswift_rt::SequenceView for __TsSelf { type Element = <Self as ::std::iter::Iterator>::Item; \
                       fn ts_elems(&self) -> impl ::std::iter::Iterator<Item = Self::Element> + '_ { ::std::iter::from_fn(move || ::rustyswift_rt::SwiftClassIterator::ts_next(self)) } }";
            out.extend(self.glue_impl(src, g, self_ty, |_, _| {}, sp));
            return out;
        }
        // `for x in borrow s` (and every algorithm, which reads `&s`): `makeIterator()` on the
        // borrowed value, or on a copy when it consumes or mutates its sequence
        let by_ref = match func("makeIterator") {
            Some(_) if is_iterator => {
                self.err(cspan, format!("type '{shown}' is its own iterator; it cannot also have a `makeIterator()`"));
                return out;
            }
            // iterates a copy, which is the iterator
            None if is_iterator => "::std::clone::Clone::clone(self)".to_string(),
            None => {
                self.err_with_note(cspan, format!("type '{shown}' does not conform to protocol 'Sequence'"), "add `func makeIterator() -> Iterator`, or declare `IteratorProtocol` too");
                return out;
            }
            Some((m, f)) => {
                let Some(ret) = f.ret.clone() else { return out };
                let (by_value, by_ref) = if m.mods.is_consuming {
                    ("self", "<__TsSelf>::makeIterator(::std::clone::Clone::clone(self))")
                } else if m.mods.is_mutating {
                    ("&mut { self }", "<__TsSelf>::makeIterator(&mut ::std::clone::Clone::clone(self))")
                } else {
                    ("&self", "<__TsSelf>::makeIterator(self)")
                };
                let src = format!(
                    "impl ::std::iter::IntoIterator for __TsSelf {{ type Item = <() as ::std::iter::Iterator>::Item; type IntoIter = (); \
                     fn into_iter(self) -> Self::IntoIter {{ Self::makeIterator({by_value}) }} }}"
                );
                let it = self.ty(&ret, super::ty::TyPos::Other);
                out.extend(self.glue_impl(&src, g, self_ty, |name, ty| match name {
                    "IntoIter" => **ty = (*it).clone(),
                    // `<It as Iterator>::Item`
                    _ => {
                        if let r::TyKind::Path(Some(q), _) = &mut ty.kind {
                            q.ty = it.clone();
                        }
                    }
                }, sp));
                // the algorithms iterate `&self`
                let src = "impl ::rustyswift_rt::sequence::SwiftElements<::rustyswift_rt::sequence::kind::Custom> for __TsSelf { type Element = <Self as ::std::iter::IntoIterator>::Item; \
                           fn ts_elems(&self) -> impl ::std::iter::Iterator<Item = Self::Element> + '_ { ::std::iter::IntoIterator::into_iter(self) } } \
                           impl ::rustyswift_rt::sequence::UserSequence for __TsSelf {}";
                out.extend(self.glue_impl(src, g, self_ty, |_, _| {}, sp));
                // a class's object iterates through its storage's `makeIterator()`
                if is_class {
                    let src = "impl ::rustyswift_rt::SwiftClassSequence for __TsSelf { type Iter = <Self as ::std::iter::IntoIterator>::IntoIter; \
                               fn ts_class_iter(this: &::std::rc::Rc<Self>) -> Self::Iter { ::std::iter::IntoIterator::into_iter(&**this) } }";
                    out.extend(self.glue_impl(src, g, self_ty, |_, _| {}, sp));
                }
                by_ref.to_string()
            }
        };
        let src = format!(
            "impl ::std::iter::IntoIterator for __TsSelf {{ type Item = <() as ::std::iter::IntoIterator>::Item; \
             type IntoIter = <() as ::std::iter::IntoIterator>::IntoIter; fn into_iter(self) -> Self::IntoIter {{ {by_ref} }} }}"
        );
        let by_ref_ty = self.rb.ty_ref(false, Box::new(self_ty.clone()), sp);
        let owned = Box::new(self_ty.clone());
        // `__TsSelf` names the type in the body; the impl is for `&__TsSelf`
        let src = src.replace("<__TsSelf>", &format!("<{}>", rustc_ast_pretty::pprust::ty_to_string(self_ty)));
        out.extend(self.glue_impl(&src, g, &by_ref_ty, |_, ty| {
            if let r::TyKind::Path(Some(q), _) = &mut ty.kind {
                q.ty = owned.clone();
            }
        }, sp));
        let src = "impl ::rustyswift_rt::ToSwiftArray for __TsSelf { type Element = <Self as ::std::iter::IntoIterator>::Item; \
                   fn ts_to_array(&self) -> ::std::vec::Vec<Self::Element> { ::std::iter::Iterator::collect(::std::iter::IntoIterator::into_iter(self)) } } \
                   impl ::rustyswift_rt::SequenceView for __TsSelf { type Element = <Self as ::rustyswift_rt::ToSwiftArray>::Element; \
                   fn ts_elems(&self) -> impl ::std::iter::Iterator<Item = Self::Element> + '_ { ::std::iter::IntoIterator::into_iter(self) } }";
        out.extend(self.glue_impl(src, g, self_ty, |_, _| {}, sp));
        out
    }
}

impl<'a> Lcx<'a> {
    /// `struct Ring: Collection { var startIndex/endIndex; func index(after:); subscript(_:) }`
    /// (#330): `impl ::rustyswift_rt::Collection` forwarding to those members, so the type passes
    /// where `C: Collection` is required and gets the protocol's algorithms; `index(before:)`
    /// adds `BidirectionalCollection`, a settable subscript `MutableCollection`, and
    /// `IntoIterator` (an `IndexingIterator`) makes `for x in ring` work.
    fn collection_conformance_impls(&mut self, conformances: &[&Type], members: &[&Item], g: &r::Generics, self_ty: &r::Ty, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut out = vec![];
        let tname = self.self_type_name().unwrap_or_default();
        let shown = crate::nested::qualified_name(&tname);
        let named: Vec<(String, Span)> = conformances
            .iter()
            .filter_map(|c| crate::index::type_head_name(c).filter(|n| super::is_collection_protocol(n)).map(|n| (n, c.span)))
            .collect();
        let has = |p: &str| named.iter().any(|(n, _)| n == p);
        let (_, cspan) = named[0].clone();
        // `startIndex`/`endIndex`: a computed property is a method, a stored one a field
        let prop = |name: &str| {
            members.iter().find_map(|m| match &m.kind {
                ItemKind::Var(v) if !m.mods.is_static => {
                    let (id, ty) = match (&v.pattern.kind, &v.ty) {
                        (PatternKind::Ident(id), t) => (id, t.clone()),
                        (PatternKind::Typed(p, t), _) if let PatternKind::Ident(id) = &p.kind => (id, Some(t.clone())),
                        _ => return None,
                    };
                    (id.name == name).then(|| (v.getter.is_some(), ty))
                }
                _ => None,
            })
        };
        let method = |label: &str| {
            members.iter().any(|m| {
                matches!(&m.kind, ItemKind::Func(f) if f.name.name == "index" && !m.mods.is_static && f.params.len() == 1
                    && f.params[0].label.as_ref().is_some_and(|l| l.name == label))
            })
        };
        let subscript = members.iter().find_map(|m| match &m.kind {
            ItemKind::Subscript(s) if !m.mods.is_static && s.params.len() == 1 && s.generics.params.is_empty() => Some(s),
            _ => None,
        });
        // a `RandomAccessCollection` whose `Index` is `Int` (a `Strideable` one) gets
        // `index(after:)` and `index(before:)`, as in Swift: `i + 1` and `i - 1`
        let int_index = has("RandomAccessCollection")
            && match prop("startIndex").and_then(|(_, t)| t) {
                Some(t) => crate::index::type_head_name(&t).is_some_and(|n| n == "Int"),
                None => subscript.is_some_and(|s| crate::index::type_head_name(&s.params[0].ty).is_some_and(|n| n == "Int")),
            };
        let (Some((start_computed, start_ty)), Some((end_computed, _)), true, Some(sub)) = (prop("startIndex"), prop("endIndex"), method("after") || int_index, subscript) else {
            self.err_with_note(
                cspan,
                format!("type '{shown}' does not conform to protocol 'Collection'"),
                "add `startIndex`, `endIndex`, `func index(after:)` and a one-parameter `subscript`",
            );
            return out;
        };
        let (after_own, bidi_own) = (method("after"), method("before"));
        let bidi = bidi_own || int_index;
        for p in ["BidirectionalCollection", "RandomAccessCollection"] {
            if has(p) && !bidi {
                let sp_ = named.iter().find(|(n, _)| n == p).map_or(cspan, |(_, s)| *s);
                self.err_with_note(sp_, format!("type '{shown}' does not conform to protocol '{p}'"), "add `func index(before:)`");
                return out;
            }
        }
        if has("MutableCollection") && sub.setter.is_none() {
            let sp_ = named.iter().find(|(n, _)| n == "MutableCollection").map_or(cspan, |(_, s)| *s);
            self.err_with_note(sp_, format!("type '{shown}' does not conform to protocol 'MutableCollection'"), "give the subscript a `set`");
            return out;
        }
        // `RangeReplaceableCollection`: `init()` and `mutating func replaceSubrange(_:with:)`
        let rrc = has("RangeReplaceableCollection");
        if rrc {
            let has_init = members.iter().any(|m| matches!(&m.kind, ItemKind::Init(i) if i.params.is_empty()))
                || (!members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)))
                    && members.iter().all(|m| match &m.kind {
                        ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => v.init.is_some(),
                        _ => true,
                    }));
            let replace = members.iter().any(|m| {
                matches!(&m.kind, ItemKind::Func(f) if f.name.name == "replaceSubrange" && m.mods.is_mutating && f.params.len() == 2
                    && f.params[0].label.is_none() && f.params[1].label.as_ref().is_some_and(|l| l.name == "with"))
            });
            if !has_init || !replace {
                let sp_ = named.iter().find(|(n, _)| n == "RangeReplaceableCollection").map_or(cspan, |(_, s)| *s);
                let need = if has_init { "add `mutating func replaceSubrange(_:with:)`" } else { "add `init()`" };
                self.err_with_note(sp_, format!("type '{shown}' does not conform to protocol 'RangeReplaceableCollection'"), need);
                return out;
            }
        }
        let get = |name: &str, computed: bool| {
            if computed { format!("Self::{name}(self)") } else { format!("::std::clone::Clone::clone(&self.{name})") }
        };
        let n = self.subscript_index(sub);
        let (start, end) = (get("startIndex", start_computed), get("endIndex", end_computed));
        let after = if after_own { "Self::index__after(self, i)" } else { "i + 1" };
        let before = if bidi_own { "Self::index__before(self, i)" } else { "i - 1" };
        let src = format!(
            "impl ::rustyswift_rt::Collection for __TsSelf {{ type Element = (); type Index = (); \
             fn startIndex(&self) -> Self::Index {{ {start} }} \
             fn endIndex(&self) -> Self::Index {{ {end} }} \
             fn index__after(&self, i: Self::Index) -> Self::Index {{ {after} }} \
             fn ts_subscript(&self, i: Self::Index) -> Self::Element {{ Self::ts_subscript_get{n}(self, i) }} }}"
        );
        let elem = self.ty(&sub.ret, super::ty::TyPos::Other);
        let index = match start_ty {
            Some(t) => self.ty(&t, super::ty::TyPos::Other),
            None => self.ty(&sub.params[0].ty, super::ty::TyPos::Other),
        };
        out.extend(self.glue_impl(&src, g, self_ty, |name, ty| **ty = if name == "Element" { (*elem).clone() } else { (*index).clone() }, sp));
        let mut more = String::from(
            "impl ::std::iter::IntoIterator for __TsSelf { type Item = <Self as ::rustyswift_rt::Collection>::Element; \
             type IntoIter = ::rustyswift_rt::IndexingIterator<Self>; fn into_iter(self) -> Self::IntoIter { ::rustyswift_rt::IndexingIterator::new(self) } } \
             impl ::rustyswift_rt::ToSwiftArray for __TsSelf { type Element = <Self as ::rustyswift_rt::Collection>::Element; \
             fn ts_to_array(&self) -> ::std::vec::Vec<Self::Element> { ::rustyswift_rt::ts_collection_array(self) } }",
        );
        // `for x in object` over a class's object (the runtime's `ForInObject`, #359)
        if self.ix.classes.contains_key(&tname) {
            more.push_str(
                " impl ::rustyswift_rt::SwiftClassSequence for __TsSelf { type Iter = ::rustyswift_rt::IndexingIterator<::std::rc::Rc<Self>>; \
                 fn ts_class_iter(this: &::std::rc::Rc<Self>) -> Self::Iter { ::rustyswift_rt::IndexingIterator::new(::std::rc::Rc::clone(this)) } }",
            );
        }
        if bidi {
            more.push_str(&format!(
                " impl ::rustyswift_rt::BidirectionalCollection for __TsSelf {{ \
                 fn index__before(&self, i: Self::Index) -> Self::Index {{ {before} }} }}"
            ));
            if has("RandomAccessCollection") {
                more.push_str(" impl ::rustyswift_rt::RandomAccessCollection for __TsSelf {}");
            }
        }
        if has("MutableCollection") {
            more.push_str(&format!(
                " impl ::rustyswift_rt::MutableCollection for __TsSelf {{ \
                 fn ts_subscript_set(&mut self, i: Self::Index, v: Self::Element) {{ Self::ts_subscript_set{n}(self, i, v) }} }}"
            ));
        }
        // `ring[a..<b]` (and `a...b`, `a...`, `..<b`, `...b`): a `Slice` keeping the base's
        // indices, unless the type declares a subscript taking that range itself
        let idx = rustc_ast_pretty::pprust::ty_to_string(&index);
        let own: Vec<String> = self
            .ix
            .subscripts
            .get(&tname)
            .into_iter()
            .flatten()
            .filter(|s| s.params.len() == 1 && s.generics.is_empty())
            .map(|s| s.params[0].ty.clone())
            .collect::<Vec<_>>()
            .iter()
            .map(|t| rustc_ast_pretty::pprust::ty_to_string(&self.ty(t, super::ty::TyPos::Other)))
            .collect();
        for range in ["Range", "RangeInclusive", "RangeFrom", "RangeTo", "RangeToInclusive"] {
            let r = format!("::std::ops::{range}<{idx}>");
            if own.iter().any(|o| o.replace(' ', "").trim_start_matches("::").ends_with(&format!("{range}<{idx}>").replace(' ', ""))) {
                continue;
            }
            more.push_str(&format!(
                " impl ::rustyswift_rt::SubscriptGet<{r}> for __TsSelf {{ type Value = ::rustyswift_rt::Slice<Self>; \
                 #[track_caller] fn ts_get(&self, r: {r}) -> Self::Value {{ ::rustyswift_rt::ts_slice(self, r) }} }}"
            ));
        }
        out.extend(self.glue_impl(&more, g, self_ty, |_, _| {}, sp));
        if rrc {
            let src = "impl ::rustyswift_rt::RangeReplaceableCollection for __TsSelf { fn ts_rrc_empty() -> Self { ::std::unreachable!() } \
                       fn replaceSubrange___with(&mut self, r: ::std::ops::Range<Self::Index>, xs: ::std::vec::Vec<Self::Element>) { Self::replaceSubrange___with(self, r, xs) } }";
            let mut items = self.glue_impl(src, g, self_ty, |_, _| {}, sp);
            // `init()`: the type's own `Self()`, lowered as any other construction
            let span = conformances[0].span;
            let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::SelfType, span }), vec![]), span };
            let empty = self.expr(&call);
            for item in items.iter_mut() {
                if let r::ItemKind::Impl(imp) = &mut item.kind {
                    for a in imp.items.iter_mut() {
                        if let r::AssocItemKind::Fn(f) = &mut a.kind
                            && f.ident.name.as_str() == "ts_rrc_empty"
                        {
                            f.body = Some(self.rb.block(thin_vec![self.rb.tail(empty.clone())], sp));
                        }
                    }
                }
            }
            out.extend(items);
        }
        out
    }
}

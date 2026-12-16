//! `AsyncStream` / `AsyncThrowingStream` and checked continuations (`docs/DESIGN.md`,
//! "Concurrency" §1.6). They lower to `::tswift_rt::task` (`task/stream.rs`). Calls on them are
//! recognized by the Swift type the lowering gives these values, as task groups are:
//! `AsyncStream<T>`, `AsyncStream<T>.Continuation`, `AsyncStream<T>.Iterator` (and the
//! `Throwing` forms), `CheckedContinuation<T, E>`.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use tswift_syntax::Span;
use tswift_syntax::ast::*;

use super::Lcx;

/// Which value of a stream a Swift type names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StreamPart {
    Stream,
    Continuation,
    Iterator,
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
    }
    path_ty(segs)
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

const STREAM_METHODS: &str = "(tswift has `yield`, `finish`, `finish(throwing:)` on a continuation, `makeAsyncIterator` on a stream, `next` on an iterator)";

impl<'a> Lcx<'a> {
    fn stream_free(&self, name: &str) -> bool {
        !self.ix.types.contains(name)
    }

    /// `(part, throwing, element type)` of a stream type, when `t` is one.
    pub fn stream_part(&self, t: &Type) -> Option<(StreamPart, bool, Option<Type>)> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let first = segs.first()?;
        let throwing = match first.name.name.as_str() {
            "AsyncStream" => false,
            "AsyncThrowingStream" => true,
            _ => return None,
        };
        if !self.stream_free(&first.name.name) {
            return None;
        }
        let elem = first.generic_args.first().filter(|t| !matches!(t.kind, TypeKind::Infer)).cloned();
        let part = match segs.get(1).map(|s| s.name.name.as_str()) {
            None => StreamPart::Stream,
            Some("Continuation") if segs.len() == 2 => StreamPart::Continuation,
            Some("Iterator" | "AsyncIterator") if segs.len() == 2 => StreamPart::Iterator,
            _ => return None,
        };
        Some((part, throwing, elem))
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
            return Some(self.rb.ty_global_generic(&["tswift_rt", "task", "CheckedContinuation"], thin_vec![v], sp));
        }
        let (part, throwing, elem) = self.stream_part(t)?;
        let e = match &elem {
            Some(e) => self.ty(e, super::ty::TyPos::Other),
            None => self.rb.ty_infer(sp),
        };
        let name = match (part, throwing) {
            (StreamPart::Stream, _) => stream_name(throwing),
            (StreamPart::Continuation, _) => "Continuation",
            (StreamPart::Iterator, false) => "AsyncStreamIterator",
            (StreamPart::Iterator, true) => "AsyncThrowingStreamIterator",
        };
        Some(self.rb.ty_global_generic(&["tswift_rt", "task", name], thin_vec![e], sp))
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
        let (part, throwing, elem) = self.stream_part(&self.type_of(b)?)?;
        match (part, n.name.as_str()) {
            (StreamPart::Stream, "makeAsyncIterator") => Some(stream_ty(StreamPart::Iterator, throwing, elem)),
            (StreamPart::Iterator, "next") => Some(Type { kind: TypeKind::Optional(Box::new(elem?)), span: Span::DUMMY }),
            _ => None,
        }
    }

    /// Does this call throw (`try await it.next()` on a throwing stream, a throwing continuation)?
    pub fn stream_call_throws(&self, e: &Expr) -> bool {
        let ExprKind::Call(callee, _) = &e.kind else { return false };
        if let Some(t) = self.continuation_fn(callee) {
            return t;
        }
        matches!(&callee.kind, ExprKind::Member(b, n) if n.name == "next"
            && self.type_of(b).and_then(|t| self.stream_part(&t)).is_some_and(|(p, t, _)| p == StreamPart::Iterator && t))
    }

    /// Calls on streams and continuations.
    pub fn stream_call(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        if let Some((throwing, elem)) = self.stream_ctor(callee, args) {
            let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else { return None };
            if c.params.as_ref().is_none_or(|p| p.len() != 1) {
                self.err(c.body.span, "a stream's body takes its continuation: `{ continuation in … }`");
                return Some(self.rb.err_expr(sp));
            }
            if args.len() > 2 || args.iter().any(|a| a.label.as_ref().is_some_and(|l| l.name == "bufferingPolicy")) {
                self.err(callee.span, "a stream's buffering policy is not supported (tswift streams buffer every element)");
            }
            self.closure_param_hint = vec![Some(stream_ty(StreamPart::Continuation, throwing, elem.clone()))];
            let clo = self.closure(c, None, false, sp);
            let f = self.stream_path(throwing, elem.as_ref(), "new", sp);
            return Some(self.rb.call(f, thin_vec![clo], sp));
        }
        if let Some((throwing, elem)) = self.make_stream(callee, args) {
            let f = self.stream_path(throwing, elem.as_ref(), "makeStream", sp);
            return Some(self.rb.call(f, ThinVec::new(), sp));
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
            let call = self.rb.call_global(&["tswift_rt", "task", f], thin_vec![clo], sp);
            let call = self.awaited(call, true, sp);
            return Some(self.stream_try(call, throwing, sp));
        }
        let ExprKind::Member(base, name) = &callee.kind else { return None };
        let bt = self.type_of(base)?;
        let nsp = self.sp(name.span);
        if let Some(throwing) = self.checked_part(&bt) {
            return Some(self.resume_call(base, name, args, throwing, sp));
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

    /// `::tswift_rt::task::AsyncStream::<T>::f`
    fn stream_path(&mut self, throwing: bool, elem: Option<&Type>, f: &str, sp: rustc_span::Span) -> Box<r::Expr> {
        let mut path = self.rb.global_path(&["tswift_rt", "task", stream_name(throwing), f], sp);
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

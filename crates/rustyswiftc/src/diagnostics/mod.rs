//! Diagnostics in Swift terms.
//!
//! rustc's diagnostics talk about the lowered Rust program: `std::vec::Vec<i64>`,
//! `ts_count`, `insert___at`, suggestions like `let mut x` or `xs.clone()`, and notes that
//! point into `core`/`alloc`. [`SwiftEmitter`] wraps rustc's normal emitter and rewrites
//! every diagnostic just before it is rendered:
//!
//! 1. messages, labels and notes: type names and mangled names are spelled the rustyswift way
//!    (see [`text`]);
//! 2. suggestions: mapped to rustyswift syntax where the mapping is obvious (`let` → `var`,
//!    `.clone()` → `copy x`, `Some(x)` → `.some(x)`, `.expect(..)` → `!`, `x.into()` →
//!    `Int32(x)`), turned into plain help text, or dropped when they are Rust-only;
//! 3. notes, labels and sub-spans outside the `.swift` file (std, core, the runtime) are hidden;
//! 4. error codes stay, but the `rustc --explain` footer is not shown.
//!
//! It is installed from `Config::psess_created` with `DiagCtxtHandle::set_emitter`. That
//! replaces the emitter rather than wrapping the existing one (which is private), so we
//! build the same emitter rustc would have built from the session options.

pub mod text;

use std::sync::Arc;

use rustc_errors::emitter::{DynEmitter, Emitter, HumanReadableErrorType, OutputTheme, TimingEvent, stderr_destination};
use rustc_errors::json::JsonEmitter;
use rustc_errors::timings::TimingRecord;
use rustc_errors::{
    CodeSuggestion, DiagInner, DiagMessage, MultiSpan, Style, Subdiag, Sublevel, Substitution, SubstitutionPart, Suggestions, TerminalUrl,
    format_diag_message,
};
use rustc_session::config::Options;
use rustc_session::output::ErrorOutputType;
use rustc_span::source_map::SourceMap;
use rustc_span::{BytePos, FileName, RemapPathScopeComponents, Span};

use text::{rewrite_code, rewrite_message, rewrite_whole_type};

/// Build the emitter rustc would use for `opts`, wrapped in a [`SwiftEmitter`].
pub fn emitter(opts: &Options, sm: Arc<SourceMap>) -> Box<DynEmitter> {
    let uo = &opts.unstable_opts;
    let inner: Box<DynEmitter> = match opts.error_format {
        ErrorOutputType::HumanReadable { kind: HumanReadableErrorType { no_graphics, short, unicode }, color_config } => Box::new(
            rustc_errors::annotate_snippet_emitter_writer::AnnotateSnippetEmitter::new(stderr_destination(color_config))
                .sm(Some(sm.clone()))
                .short_message(short)
                .diagnostic_width(opts.diagnostic_width)
                .macro_backtrace(uo.macro_backtrace)
                .track_diagnostics(uo.track_diagnostics)
                .terminal_url(TerminalUrl::No)
                .theme(if unicode { OutputTheme::Unicode } else { OutputTheme::Ascii })
                .ignored_directories_in_source_blocks(uo.ignore_directory_in_diagnostics_source_blocks.clone())
                .no_graphics(no_graphics)
                .ui_testing(uo.ui_testing),
        ),
        ErrorOutputType::Json { pretty, json_rendered, color_config } => Box::new(
            JsonEmitter::new(Box::new(std::io::BufWriter::new(std::io::stderr())), Some(sm.clone()), pretty, json_rendered, color_config)
                .ui_testing(uo.ui_testing)
                .ignored_directories_in_source_blocks(uo.ignore_directory_in_diagnostics_source_blocks.clone())
                .diagnostic_width(opts.diagnostic_width)
                .macro_backtrace(uo.macro_backtrace)
                .track_diagnostics(uo.track_diagnostics)
                .terminal_url(TerminalUrl::No),
        ),
    };
    let raw = std::env::var_os("RUSTYSWIFT_RUST_DIAGNOSTICS").is_some_and(|v| !v.is_empty() && v != "0");
    Box::new(SwiftEmitter { inner, sm, raw, held: vec![], pending: vec![], after_pending: vec![], flow: vec![], shown_warnings: 0, sendable_shown: Default::default(), dropped_errors: 0 })
}

thread_local! {
    /// The program's declarations other than top-level code (`set_declarations`).
    static DECLARATIONS: std::cell::RefCell<Vec<rustc_span::Span>> = const { std::cell::RefCell::new(vec![]) };
}

/// Records the spans of the program's declarations other than top-level code (functions, types,
/// extensions), whose errors are shown after the top-level code's, as Swift reports them.
pub fn set_declarations(spans: Vec<rustc_span::Span>) {
    DECLARATIONS.with(|d| *d.borrow_mut() = spans);
}

/// An error held until its phase ends: `resolve` for a name that resolves to nothing, `of_flow`
/// for what Rust says of a body that ends without a value.
struct Pending {
    resolve: bool,
    of_flow: bool,
    d: DiagInner,
}

pub struct SwiftEmitter {
    inner: Box<DynEmitter>,
    sm: Arc<SourceMap>,
    /// `RUSTYSWIFT_RUST_DIAGNOSTICS=1`: rustc's own wording, for debugging the lowering
    raw: bool,
    /// while [`borrow_probe`] is on: the diagnostics held back until the compilation ends
    held: Vec<DiagInner>,
    /// the errors of the current phase, shown in source order when it ends (rustc reports a
    /// phase's errors as it finds them; Swift, and a reader, start at the first in the source)
    pending: Vec<Pending>,
    /// the warnings that came after the pending errors, shown after them
    after_pending: Vec<DiagInner>,
    /// the flow errors (a missing `return`, `lower::missing_returns`): Swift reports them only
    /// for a program that type-checks, so they are shown when the compilation ends if the only
    /// other errors are what Rust says of the same functions (a body that ends in `()`)
    flow: Vec<DiagInner>,
    /// warnings shown: rustc's closing count ("2 warnings emitted") also counts the warnings
    /// about generated code that are not shown, so it is replaced by this one
    shown_warnings: usize,
    /// the Sendable errors shown, by message and primary span: in threaded mode a value that is
    /// not Sendable fails `SwiftSendable`, `Send` and `Sync` at once, which is one Swift error
    sendable_shown: std::collections::HashSet<(String, u32, u32)>,
    /// errors not shown as duplicates of one already shown: rustc's "aborting due to N previous
    /// errors" counts them
    dropped_errors: usize,
}

/// A value passed where a Rust function takes a reference: a `String` for a `&str`, `&String`
/// or a pattern, a `PathBuf`, a `[UInt8]` or a struct for a `&T` (#427).
///
/// The lowering cannot see a Rust callee's parameter types, so it lowers an argument by value
/// and records it as a candidate. While the probe is on, the emitter holds back every
/// diagnostic and looks for rustc's own fix for such an argument: an `E0308`/`E0277` with a
/// suggestion that inserts `&` before a candidate. If there is one, the held diagnostics are
/// dropped and the driver lowers and checks the crate again with those arguments borrowed
/// (`main.rs`); otherwise they are shown as they would have been.
pub mod borrow_probe {
    use crate::fx::{HashMap, HashSet};
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct Probe {
        /// hold diagnostics back: a further lowering may follow
        pub on: bool,
        /// candidate arguments: rustc span `(lo, hi)` → rustyswift span
        pub candidates: HashMap<(u32, u32), rustyswift_syntax::Span>,
        /// candidates rustc wants borrowed
        pub hits: HashSet<rustyswift_syntax::Span>,
        /// arguments lent as temporaries: rustc span `(lo, hi)` → rustyswift span
        pub temps: HashMap<(u32, u32), rustyswift_syntax::Span>,
        /// lent temporaries rustc found dropped while still borrowed (`E0716`)
        pub hoists: HashSet<rustyswift_syntax::Span>,
    }

    impl Probe {
        /// a further lowering will follow
        pub fn retry(&self) -> bool {
            !self.hits.is_empty() || !self.hoists.is_empty()
        }
    }

    pub static PROBE: Mutex<Option<Probe>> = Mutex::new(None);

    pub fn with<R>(f: impl FnOnce(&mut Probe) -> R) -> R {
        let mut g = PROBE.lock().unwrap_or_else(|e| e.into_inner());
        f(g.get_or_insert_with(Probe::default))
    }
}

impl SwiftEmitter {
    /// rustc's fix for a candidate argument is to borrow it (see [`borrow_probe`])
    fn borrow_fix(diag: &DiagInner, p: &borrow_probe::Probe) -> Option<rustyswift_syntax::Span> {
        if !diag.code.is_some_and(|c| matches!(c.to_string().as_str(), "E0308" | "E0277")) {
            return None;
        }
        let Suggestions::Enabled(sugs) = &diag.suggestions else { return None };
        let spans = diag.span.primary_spans();
        sugs.iter().flat_map(|s| &s.substitutions).find_map(|sub| match sub.parts.as_slice() {
            [part] if part.snippet == "&" && part.span.lo() == part.span.hi() => spans
                .iter()
                .filter(|sp| sp.lo() == part.span.lo())
                .find_map(|sp| p.candidates.get(&(sp.lo().0, sp.hi().0)).copied()),
            _ => None,
        })
    }

    /// Shows the pending errors in Swift's order: the top-level code's, then the declarations'
    /// (Swift type-checks function bodies last), each in source order, a line's names that
    /// resolve to nothing first (Swift looks an expression's names up before it type-checks
    /// it). The sort is stable: one place's errors keep theirs. With flow errors held, only at
    /// the `last` flush, the compilation's end.
    fn flush(&mut self, last: bool) {
        if !self.flow.is_empty() {
            if !last {
                return;
            }
            let flow = std::mem::take(&mut self.flow);
            if self.pending.iter().all(|p| p.of_flow) {
                self.dropped_errors += self.pending.len();
                self.pending = flow.into_iter().map(|d| Pending { resolve: false, of_flow: true, d }).collect();
            } else {
                // (Swift reports the other errors; what Rust says of the bodies waits with them)
                let n = self.pending.len();
                self.pending.retain(|p| !p.of_flow);
                self.dropped_errors += flow.len() + n - self.pending.len();
            }
        }
        let mut pending = std::mem::take(&mut self.pending);
        let decls = DECLARATIONS.with(|d| d.borrow().clone());
        pending.sort_by_cached_key(|p| match p.d.span.primary_span() {
            Some(sp) => {
                let loc = self.sm.lookup_char_pos(sp.lo());
                (decls.iter().any(|d| d.contains(sp)), loc.file.start_pos.0, loc.line, !p.resolve, sp.lo().0)
            }
            None => (true, u32::MAX, usize::MAX, true, u32::MAX),
        });
        for Pending { d, .. } in pending {
            self.inner.emit_diagnostic(d);
        }
        for d in std::mem::take(&mut self.after_pending) {
            self.inner.emit_diagnostic(d);
        }
    }

    fn show(&mut self, diag: DiagInner) {
        if self.raw {
            self.inner.emit_diagnostic(diag);
            return;
        }
        // (a diagnostic without a place, "aborting due to …", or a fatal one ends the phase;
        // the last two, the compilation)
        let fatal = matches!(diag.level(), rustc_errors::Level::Fatal);
        if diag.span.primary_spans().is_empty() || fatal {
            let aborting = matches!(diag.messages.as_slice(), [(m, _)] if m.as_str().is_some_and(|t| t.starts_with("aborting due to ")));
            self.flush(fatal || aborting);
        }
        if diag.span.primary_spans().is_empty()
            && let [(m, _)] = diag.messages.as_slice()
            && let Some(text) = m.as_str()
            && let Some(rest) = closing_count(text)
        {
            // "1 warning emitted", "aborting due to 2 previous errors; 1 warning emitted"
            let (head, _) = rest;
            let head = head.map(|h| self.recount(h));
            let head = head.as_deref();
            let n = self.shown_warnings;
            let count = format!("{n} warning{} emitted", if n == 1 { "" } else { "s" });
            let text = match (head, n) {
                (None, 0) => return,
                (None, _) => count,
                (Some(h), 0) => h.to_string(),
                (Some(h), _) => format!("{h}; {count}"),
            };
            let mut d = diag;
            d.messages = vec![(DiagMessage::from(text), Style::NoStyle)];
            self.inner.emit_diagnostic(d);
            return;
        }
        // "aborting due to 3 previous errors", less the duplicates not shown
        if self.dropped_errors > 0
            && diag.span.primary_spans().is_empty()
            && let [(m, _)] = diag.messages.as_slice()
            && let Some(text) = m.as_str()
            && text.starts_with("aborting due to ")
        {
            let text = self.recount(text);
            let mut d = diag;
            d.messages = vec![(DiagMessage::from(text), Style::NoStyle)];
            self.inner.emit_diagnostic(d);
            return;
        }
        // (a name that resolves to nothing)
        let resolve = diag.code.is_some_and(|c| matches!(c.to_string().as_str(), "E0405" | "E0412" | "E0422" | "E0423" | "E0425" | "E0433" | "E0531" | "E0532"));
        if let Some(diag) = self.swiftify(diag) {
            if matches!(diag.level(), rustc_errors::Level::Warning(_)) {
                self.shown_warnings += 1;
            }
            // one Swift error for a value that fails `SwiftSendable`, `Send` and `Sync`, and for
            // a name defined twice
            if diag.is_error()
                && let [(m, _)] = diag.messages.as_slice()
                && let Some(text) = m.as_str()
                && (text.ends_with("does not conform to the 'Sendable' protocol")
                    || text.contains("in a '@Sendable' closure")
                    // a type and its generated helper trait (`__TsClone_P`), both defined twice
                    || (text.starts_with("the name `") && text.ends_with("` is defined multiple times"))
                    || text.starts_with("invalid redeclaration of `"))
                && let Some(sp) = diag.span.primary_span()
                && !self.sendable_shown.insert((text.to_string(), sp.lo().0, sp.hi().0))
            {
                self.dropped_errors += 1;
                return;
            }
            let text = |m: &DiagMessage| m.as_str().map(|t| t.to_string()).unwrap_or_default();
            let message = diag.messages.iter().map(|(m, _)| text(m)).collect::<String>();
            if diag.is_error() && diag.code.is_none() && message.starts_with("missing return in ") {
                self.flow.push(diag);
                return;
            }
            if diag.is_error() && diag.span.primary_span().is_some() && !matches!(diag.level(), rustc_errors::Level::Fatal) {
                // (what Rust says of a body that ends without a value)
                let labels = diag.span.span_labels().into_iter().filter_map(|l| l.label.as_ref().map(text)).collect::<Vec<_>>();
                let of_flow = message.contains("may be missing an `else` clause")
                    || (message == "mismatched types" && labels.iter().any(|l| l.ends_with("found `Void`") || l.starts_with("implicitly returns `Void`")));
                self.pending.push(Pending { resolve, of_flow, d: diag });
            } else if !self.pending.is_empty() && diag.span.primary_span().is_some() && !diag.is_error() {
                // (a warning that came after the held errors stays after them, as rustc's did)
                self.after_pending.push(diag);
            } else {
                self.inner.emit_diagnostic(diag);
            }
        }
    }

    /// "aborting due to N previous errors" with N less the errors not shown as duplicates.
    fn recount(&self, text: &str) -> String {
        let Some(rest) = text.strip_prefix("aborting due to ").filter(|_| self.dropped_errors > 0) else { return text.to_string() };
        let (n, tail) = rest.split_once(' ').unwrap_or((rest, ""));
        let Ok(n) = n.parse::<usize>() else { return text.to_string() };
        let n = n.saturating_sub(self.dropped_errors).max(1);
        let tail = tail.trim_start_matches("previous errors").trim_start_matches("previous error");
        let what = if n == 1 { "previous error" } else { "previous errors" };
        format!("aborting due to {n} {what}{tail}")
    }
}

impl Drop for SwiftEmitter {
    fn drop(&mut self) {
        let held = std::mem::take(&mut self.held);
        if !held.is_empty() && !borrow_probe::with(|p| p.retry()) {
            for d in held {
                self.show(d);
            }
        }
        self.flush(true);
    }
}

impl Emitter for SwiftEmitter {
    fn emit_diagnostic(&mut self, diag: DiagInner) {
        let hold = borrow_probe::with(|p| {
            if p.on
                && let Some(sp) = Self::borrow_fix(&diag, p)
            {
                p.hits.insert(sp);
            }
            // a lent temporary dropped while still borrowed (`let it = csv.split("\(sep)")`)
            if p.on
                && diag.code.is_some_and(|c| c.to_string() == "E0716")
                && let Some(sp) = diag.span.primary_spans().iter().find_map(|sp| p.temps.get(&(sp.lo().0, sp.hi().0)).copied())
            {
                p.hoists.insert(sp);
            }
            p.on
        });
        if hold {
            self.held.push(diag);
        } else {
            self.show(diag);
        }
    }
    fn emit_artifact_notification(&mut self, path: &std::path::Path, artifact_type: &str) {
        self.inner.emit_artifact_notification(path, artifact_type);
    }
    fn emit_timing_section(&mut self, record: TimingRecord, event: TimingEvent) {
        self.inner.emit_timing_section(record, event);
    }
    fn emit_future_breakage_report(&mut self, diags: Vec<DiagInner>) {
        let diags = diags.into_iter().filter_map(|d| self.swiftify(d)).collect();
        self.inner.emit_future_breakage_report(diags);
    }
    fn emit_unused_externs(&mut self, lint_level: rustc_lint_defs::Level, unused_externs: &[&str]) {
        self.inner.emit_unused_externs(lint_level, unused_externs);
    }
    /// Error codes stay in the header, but `rustc --explain` explains Rust, not rustyswift.
    fn should_show_explain(&self) -> bool {
        false
    }
    fn supports_color(&self) -> bool {
        self.inner.supports_color()
    }
    fn source_map(&self) -> Option<&SourceMap> {
        self.inner.source_map()
    }
}

/// Threaded mode: the type of rustc's "`Log` cannot be sent between threads safely" (or "shared"),
/// which a `Sendable` bound's `Send + Sync` reports beside `SwiftSendable`.
fn thread_safety_type(title: &str) -> Option<&str> {
    let t = title.strip_suffix(" cannot be sent between threads safely").or_else(|| title.strip_suffix(" cannot be shared between threads safely"))?;
    t.strip_prefix('`')?.strip_suffix('`')
}

/// A span label: like a message, but rustc also labels operands with a bare type
/// (`std::option::Option<i64>`, no backticks).
fn rewrite_label(label: &str) -> String {
    if !label.contains('`')
        && let Some(t) = rewrite_whole_type(label)
    {
        return t;
    }
    rewrite_message(label)
}

/// Swift's wording for rustc's unused-binding lints: `unused variable: `x`` and
/// `variable `x` is assigned to, but never used`.
/// `declared_var`: the binding is written `var x` (Swift says "variable"; otherwise "immutable
/// value", #228).
fn swift_unused_warning(title: &str, declared_var: bool) -> Option<String> {
    let name = |s: &str| s.trim_start_matches('`').trim_end_matches('`').to_string();
    if let Some(rest) = title.strip_prefix("unused variable: ") {
        let what = if declared_var { "variable" } else { "immutable value" };
        return Some(format!("{what} '{}' was never used; consider replacing with '_' or removing it", name(rest)));
    }
    if let Some(rest) = title.strip_prefix("variable ")
        && let Some(n) = rest.strip_suffix(" is assigned to, but never used")
    {
        return Some(format!("variable '{}' was written to, but never read", name(n)));
    }
    None
}

/// Rust operator traits: rustyswift has operators, not `Add`/`Sub` protocols.
const OPERATOR_TRAITS: &[&str] =
    &["`Add", "`Sub", "`Mul", "`Div", "`Rem", "`Neg", "`Not", "`BitAnd", "`BitOr", "`BitXor", "`Shl", "`Shr", "`AddAssign", "`SubAssign", "`MulAssign", "`DivAssign"];

/// Notes that only make sense for Rust (lint attributes, Rust book links, deref coercions,
/// lists of std impls, operator traits).
fn is_rust_only_note(msg: &str) -> bool {
    (msg.starts_with("`#[") && msg.contains("on by default"))
        || msg.contains("the following other types implement")
        || (msg.contains("trait") || msg.contains("conform")) && OPERATOR_TRAITS.iter().any(|t| msg.contains(t))
        || msg.contains("doc.rust-lang.org")
        || msg.contains("deref coercion")
        || msg.starts_with("required by a bound in")
        || msg.starts_with("the full name for the type has been written to")
        || msg.contains("closure form instead")
        // E0053's "for that trait implementation, expected `fn(&Sq) -> f64`, found …": the
        // signatures in Rust's spelling (the labels say it in Swift types)
        || msg.starts_with("for that trait implementation, ")
        // E0046's "implement the missing item: `fn area(&self) -> f64 { todo!() }`": a stub in
        // Rust (the error itself suggests adding the protocol stubs)
        || msg.contains("todo!()")
        || msg.starts_with("expected signature `")
        // E0308's "a type parameter was expected, but a different one was found; you might be
        // missing a type parameter or trait bound" (and its link)
        || msg.starts_with("a type parameter was expected")
        // E0599's "items from traits can only be used if the trait is implemented and in scope"
        // (every extension and protocol of the program is in scope)
        || msg.starts_with("items from traits can only be used if")
        // E0277's "the question mark operation (`?`) implicitly performs a conversion on the
        // error value using the `From` trait"
        || msg.starts_with("the question mark operation")
        // "`Point` implements trait `Hashable`:" and its list of Rust impls
        || msg.lines().next().is_some_and(|l| l.contains("` implements trait `") && l.ends_with(':'))
        // E0423's "a macro named `print` exists in another namespace" (`print!`)
        || (msg.starts_with("a macro named `") && msg.ends_with("` exists in another namespace"))
        || msg.starts_with("type parameters must be constrained to match other types")
        // which of the runtime's same-named trait methods a call reached (`append` on an Array
        // and on a String), and those not imported
        || msg.contains("call is resolved to the method in")
        || (msg.starts_with("additionally, there ") && (msg.contains("isn't in scope") || msg.contains("aren't in scope")))
}

impl SwiftEmitter {
    fn swiftify(&self, mut diag: DiagInner) -> Option<DiagInner> {
        let args = std::mem::take(&mut diag.args);
        let fmt = |m: &DiagMessage| -> String { format_diag_message(m, &args).into_owned() };

        let title = diag.messages.iter().map(|(m, _)| fmt(m)).collect::<String>();
        // The injected `use rustyswift_rt::prelude::*` has an empty-looking path.
        if !diag.is_error() && title == "unused import: ``" {
            return None;
        }
        // rustc's unused-value lints, in Swift's words (#189)
        if !diag.is_error()
            && let Some(msg) = swift_unused_warning(&title, self.declared_var(&diag.span))
        {
            diag.messages = vec![(DiagMessage::from(msg), Style::NoStyle)];
            diag.children.clear();
            diag.suggestions = Suggestions::Enabled(vec![]);
            diag.span = self.rewrite_multispan(&diag.span, &fmt, true);
            diag.args = args;
            return Some(diag);
        }
        // a `@Sendable` closure is `Fn` (it may run concurrently with itself): mutating what it
        // captured is Swift's "mutation of captured var 'x' in concurrently-executing code"
        if diag.is_error()
            && let Some(name) = title
                .strip_prefix("cannot assign to `")
                .and_then(|r| r.strip_suffix("`, as it is a captured variable in a `Fn` closure"))
                .or_else(|| title.strip_prefix("cannot borrow `").and_then(|r| r.strip_suffix("` as mutable, as it is a captured variable in a `Fn` closure")))
            && !name.contains(['.', '*', '['])
        {
            diag.messages = vec![(DiagMessage::from(format!("mutation of captured var '{name}' in concurrently-executing code")), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
            }
            diag.span = self.rewrite_multispan(&span, &fmt, true);
            diag.children = vec![help(format!("the closure may run concurrently with itself (a '@Sendable' closure, or an escaping async one that tasks share), so it cannot change '{name}'; return the new value, or keep it in an actor"))];
            diag.suggestions = Suggestions::Enabled(vec![]);
            diag.args = args;
            return Some(diag);
        }
        // `s.trim_matches(sep)` with a string pattern: Rust trims both ends only with a pattern
        // that can be searched from either end (#427)
        if diag.is_error() && title.contains("DoubleEndedSearcher") && title.contains("StrSearcher") {
            diag.messages = vec![(DiagMessage::from("`trim_matches` cannot trim a string pattern from both ends"), Style::NoStyle)];
            diag.children = vec![help(
                "pass a one-character literal (`\"-\"`), a `Unicode.Scalar` or a function from `Unicode.Scalar` to `Bool`; to trim a string, call `trim_start_matches` and then `trim_end_matches`".into(),
            )];
            diag.suggestions = Suggestions::Enabled(vec![]);
            diag.span = self.rewrite_multispan(&diag.span, &fmt, true);
            diag.args = args;
            return Some(diag);
        }
        diag.messages = rewrite_parts(&diag.messages, &fmt);
        if let Some(d) = self.interpolation_error(&mut diag, &fmt) {
            return Some(d);
        }
        let suggestions = std::mem::replace(&mut diag.suggestions, Suggestions::Enabled(vec![])).unwrap_tag();
        diag.span = self.rewrite_multispan(&diag.span, &fmt, true);

        // a closure whose `$n` count does not fit its function type (#317)
        let closure_arity = diag
            .children
            .iter()
            .map(|c| c.messages.iter().map(|(m, _)| fmt(m)).collect::<String>())
            .find_map(|m| m.strip_prefix("expected a closure taking ").map(str::to_string));
        // the children's text before the Rust-only ones are dropped: a member's unmet `where`
        // clause is read from them (`member_requirement`)
        let child_texts: Vec<String> = diag.children.iter().map(|c| rewrite_message(&c.messages.iter().map(|(m, _)| fmt(m)).collect::<String>())).collect();
        // (the extension a "`__Ext_Array_1` defines an item `total`" note points at)
        let ext_snippet = diag
            .children
            .iter()
            .zip(&child_texts)
            .find(|(_, t)| t.contains(" defines an item `"))
            .and_then(|(c, _)| c.span.primary_span())
            .and_then(|sp| self.local(sp))
            .and_then(|sp| self.snippet(sp));
        let mut children = Vec::with_capacity(diag.children.len());
        for child in std::mem::take(&mut diag.children) {
            let msg = child.messages.iter().map(|(m, _)| fmt(m)).collect::<String>();
            // a deprecation warning: say how to silence it in rustyswift
            if msg == "`#[warn(deprecated)]` on by default" {
                children.push(Subdiag {
                    level: child.level,
                    messages: vec![(DiagMessage::from("`@allow(deprecated)` on a declaration silences this warning inside it"), Style::NoStyle)],
                    span: MultiSpan::new(),
                });
                continue;
            }
            if is_rust_only_note(&msg) || is_rust_only_note(&rewrite_message(&msg)) {
                continue;
            }
            // a note/help whose span lies entirely outside the .swift file is std/runtime detail
            if child.span.has_primary_spans() && !child.span.primary_spans().iter().any(|sp| self.local(*sp).is_some()) {
                continue;
            }
            children.push(Subdiag {
                level: child.level,
                messages: rewrite_parts(&child.messages, &fmt),
                span: self.rewrite_multispan(&child.span, &fmt, false),
            });
        }

        let mut kept = vec![];
        for s in suggestions {
            match self.rewrite_suggestion(s, &diag, &fmt) {
                Rewritten::Keep(s) => kept.push(s),
                Rewritten::Help(h) => children.push(help(h)),
                Rewritten::Drop => {}
            }
        }
        // A throwing call used as a value: rustyswift's `throws` lowers to `Result`.
        let title: String = diag.messages.iter().map(|(m, _)| fmt(m)).collect();
        // `map.get(borrow k)` with `k` already a borrow (an element of a Rust collection): the
        // key is lent twice (`&&String`)
        if rewrite_message(&title).contains("does not conform to protocol `Borrow<borrowing ") {
            children.retain(|c| c.level != Sublevel::Help);
            let arg = diag.span.primary_span().and_then(|sp| self.snippet(sp)).map(|t| t.trim_start_matches("borrow ").trim().to_string()).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.'));
            let arg = arg.unwrap_or_else(|| "key".into());
            children.push(help(format!("`{arg}` is already a borrow (an element of a Rust collection): pass `{arg}` without `borrow`, and it is passed on as it is")));
        }
        // `Date()`, `CharacterSet.letters`: a Foundation type, which rustyswift leaves out (#427)
        // (out of line: errors are emitted deep in the lowering's recursion)
        // (rustc's similar-name suggestions stay: `Date` for a program's own `Dates`)
        if let Some(h) = foundation_type_help(&title) {
            children.push(help(h));
        }
        // `out.status` on a Rust value whose type the compiler did not know: read as a getter
        if title.starts_with("no method named `") && diag.span.span_labels_raw().iter().any(|(_, l)| fmt(l) == "field, not a method") {
            children.retain(|c| c.level != Sublevel::Help);
            children.push(help("this is a field of a Rust value: give the value its type (`let out: Output = try cmd.output()`) so the member reads the field".into()));
        }
        if title == "mismatched types" && diag.span.span_labels_raw().iter().any(|(_, l)| fmt(l).contains("found `Result<")) {
            children.push(help("calls to a `throws` function must be marked with `try`".into()));
        }
        if title.contains(" signature, found `{closure@")
            && let Some(arity) = &closure_arity
            && let Some((want, got)) = arity.split_once(", but one taking ")
        {
            let got = got.trim_end_matches(" was given");
            diag.messages = vec![(DiagMessage::from(format!("contextual closure type expects {want}, but the closure uses {got}")), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
            }
            diag.span = span;
            children = vec![help("a closure's `$n` must match the parameters of its function type: `$1` is the second parameter".to_string())];
            kept.clear();
        }
        // a member whose `where` clause the instantiation does not meet, in Swift's words:
        // "instance method `same()` requires the types `Int` and `String` be equivalent"
        if diag.is_error()
            && (runtime_trait_error(&title).is_none() || title.contains("protocol `SubscriptGet"))
            && let Some(msg) = self.member_requirement(&title, &child_texts, ext_snippet.as_deref(), &diag)
        {
            diag.messages = vec![(DiagMessage::from(msg), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
            }
            diag.span = span;
            children.retain(|c| c.level == Sublevel::Help && c.messages.iter().any(|(m, _)| fmt(m).contains("does not conform to protocol")));
            kept.clear();
        // `T: Sendable` (`rustyswift_rt::SwiftSendable`, an auto trait): rustc names the part
        // that is not Sendable, which for a class is its self pointer
        // (the lowering's own report, with no error code, is in Swift's words already: `sendable.rs`)
        } else if let Some(ty) = title
            .strip_prefix("type '")
            .and_then(|r| r.strip_suffix("' does not conform to the 'Sendable' protocol"))
            .or_else(|| thread_safety_type(&title))
            .filter(|_| diag.code.is_some())
        {
            let ty = ty.strip_prefix("rustyswift_rt::SelfRef<").and_then(|t| t.strip_suffix('>')).unwrap_or(ty);
            let mut ty = rewrite_code(ty);
            // a trait object prints in parentheses: `((Int) -> Int)`
            if let Some(inner) = ty.strip_prefix('(').and_then(|t| t.strip_suffix(')'))
                && inner.chars().try_fold(0i32, |d, c| {
                    let d = d + (c == '(') as i32 - (c == ')') as i32;
                    (d >= 0).then_some(d)
                }) == Some(0)
            {
                ty = inner.to_string();
            }
            // a `@Sendable` closure that captures it: "required because `c` is used within this
            // closure", at the use
            let capture = children.iter().find_map(|c| {
                let m: String = c.messages.iter().map(|(m, _)| fmt(m)).collect();
                let name = m.strip_prefix("required because `")?.strip_suffix("` is used within this closure")?.to_string();
                Some((name, c.span.primary_span()?))
            });
            let mut span = MultiSpan::new();
            match &capture {
                Some((name, at)) => {
                    diag.messages = vec![(DiagMessage::from(format!("capture of '{name}' with non-Sendable type '{ty}' in a '@Sendable' closure")), Style::NoStyle)];
                    span.push_primary_span(*at);
                    span.push_span_label(*at, format!("'{ty}' is not 'Sendable'"));
                }
                None => {
                    diag.messages = vec![(DiagMessage::from(format!("type '{ty}' does not conform to the 'Sendable' protocol")), Style::NoStyle)];
                    for sp in diag.span.primary_spans() {
                        span.push_primary_span(*sp);
                        span.push_span_label(*sp, format!("'{ty}' is not 'Sendable'"));
                    }
                }
            }
            diag.span = span;
            children.retain(|c| {
                let m: String = c.messages.iter().map(|(m, _)| fmt(m)).collect();
                !m.contains("SwiftSendable")
                    && !m.contains("RcInner")
                    && !m.contains("pattern_type")
                    && !m.contains("is used within this closure")
                    && !(m.starts_with("the trait `") && (m.contains("Send` is not implemented") || m.contains("Sync` is not implemented")))
                    && m != format!("required because it appears within the type `{ty}`")
            });
            kept.clear();
        // the runtime's helper traits, in Swift's words (#317)
        } else if let Some((mut msg, label, note)) = runtime_trait_error(&title) {
            // `[1] + 1` also fails the `+=` that `+` is built on: the operator written
            if title.contains("protocol `SwiftConcatAssign<")
                && let Some(sp) = diag.span.primary_span()
                && !self.snippet(sp).is_some_and(|s| s.contains("+="))
                && !self.sm.span_to_next_source(sp).is_ok_and(|s| s.trim_start().starts_with("+="))
            {
                msg = msg.replacen("`+=`", "`+`", 1);
            }
            diag.messages = vec![(DiagMessage::from(msg), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
                span.push_span_label(*sp, label.clone());
            }
            diag.span = span;
            children = note.into_iter().map(help).collect();
            kept.clear();
        }
        // `Double(k)` with `k: Int?`: the runtime's conversion trait has no such source (#317)
        // (or Rust's `From`, for a `String` or a `Character`)
        if let Some(rest) = title.strip_prefix("type `")
            && let Some((target, rest)) = rest.split_once('`')
            && let Some(source) = rest
                .strip_prefix(" does not conform to protocol `ConvertFrom<")
                .or_else(|| rest.strip_prefix(" does not conform to protocol `From<"))
                .and_then(|r| r.strip_suffix(">`"))
        {
            let source = source.strip_prefix("borrowing ").unwrap_or(source);
            diag.messages = vec![(DiagMessage::from(format!("no exact matches in call to initializer of `{target}`")), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
                span.push_span_label(*sp, format!("`{target}(_:)` does not take a `{source}`"));
            }
            diag.span = span;
            children = vec![help(if source.ends_with('?') {
                "unwrap the optional first (`if let`, `guard let` or `??`)".to_string()
            } else {
                format!("convert the value to a number or a string before passing it to `{target}(_:)`")
            })];
            kept.clear();
        }
        // E0046: a conformance that misses requirements, in Swift's words: "type 'Sq' does not
        // conform to protocol 'Shape'", with each missing requirement's declaration
        if let Some(missing) = title.strip_prefix("type does not conform to protocol: missing ")
            && let Some(primary) = diag.span.primary_span()
            && let Some(ty) = self.snippet(primary).and_then(|d| decl_name(&d))
            && let Some(proto) = diag.span.span_labels_raw().iter().find(|(sp, _)| *sp != primary).and_then(|(sp, _)| self.enclosing_protocol(*sp))
        {
            diag.messages = vec![(DiagMessage::from(format!("type '{ty}' does not conform to protocol '{proto}'")), Style::NoStyle)];
            // (at the type's name, as Swift reports it)
            let at = self.snippet(primary).and_then(|d| d.find(&format!(" {ty}")).map(|i| i + 1));
            let named = at.map_or(primary, |i| primary.with_lo(primary.lo() + BytePos(i as u32)).with_hi(primary.lo() + BytePos((i + ty.len()) as u32)));
            let mut span = MultiSpan::new();
            span.push_primary_span(named);
            span.push_span_label(named, format!("missing {missing}"));
            for (sp, l) in diag.span.span_labels_raw() {
                if *sp != primary {
                    let name = fmt(l);
                    let name = name.split('`').nth(1).unwrap_or("");
                    span.push_span_label(*sp, format!("protocol requires `{name}`"));
                }
            }
            diag.span = span;
            diag.code = None;
            children.retain(|c| c.level != Sublevel::Help);
            children.push(help("do you want to add protocol stubs?".into()));
            kept.clear();
        }
        // E0428 / E0124: a member declared twice, in Swift's words, at the second one's name (a
        // second declaration that does not spell the name is two names the lowering mangles
        // alike: Rust's words)
        if let Some(name) = title
            .strip_prefix("the name `")
            .and_then(|r| r.strip_suffix("` is defined multiple times"))
            .or_else(|| title.strip_prefix("field `").and_then(|r| r.strip_suffix("` is already declared")))
            .map(|n| n.rsplit('.').next().unwrap_or(n).to_string())
            && let Some(primary) = diag.span.primary_span()
            // (`scaled(by:)` is found by its base name)
            && let base = name.split('(').next().unwrap_or(&name)
            && let Some(i) = self.snippet(primary).and_then(|d| word_at(&d, base))
        {
            let named = primary.with_lo(primary.lo() + BytePos(i as u32)).with_hi(primary.lo() + BytePos((i + base.len()) as u32));
            diag.messages = vec![(DiagMessage::from(format!("invalid redeclaration of `{name}`")), Style::NoStyle)];
            let mut span = MultiSpan::new();
            span.push_primary_span(named);
            for (sp, _) in diag.span.span_labels_raw() {
                if *sp != primary {
                    span.push_span_label(*sp, format!("`{name}` previously declared here"));
                }
            }
            diag.span = span;
            children.retain(|c| c.level == Sublevel::Help);
        }
        // E0072: a value type that stores itself (#371), in Swift's words
        if let Some(rest) = title.strip_prefix("recursive type").or_else(|| title.strip_prefix("recursive types"))
            && title.ends_with("infinite size")
            && let Some(name) = rest.split('`').nth(1)
        {
            let primary = diag.span.primary_spans().first().copied();
            let decl = primary.and_then(|sp| self.snippet(sp)).unwrap_or_default();
            let is_enum = decl.split_whitespace().any(|w| w == "enum");
            let msg = if is_enum {
                format!("recursive enum '{name}' is not marked 'indirect'")
            } else {
                format!("value type '{name}' cannot have a stored property that recursively contains it")
            };
            diag.messages = vec![(DiagMessage::from(msg), Style::NoStyle)];
            let mut span = MultiSpan::new();
            if let Some(sp) = primary {
                span.push_primary_span(sp);
            }
            let label = if is_enum { format!("this case's payload contains '{name}'") } else { format!("this stored property contains '{name}'") };
            for (sp, _) in diag.span.span_labels_raw() {
                if Some(*sp) != primary {
                    span.push_span_label(*sp, label.clone());
                }
            }
            diag.span = span;
            diag.code = None;
            children = vec![help(if is_enum {
                format!("mark it `indirect enum {name}`, or the case `indirect case`")
            } else {
                format!("store it in a class, an array (`[{name}]`) or an `indirect enum` instead")
            })];
            kept.clear();
        }
        // `line[at...]` with a byte offset from `find`: integer ranges on a String count
        // characters; byte offsets take `bytes:` (#440, #445)
        // `guard += 1` on a `MutexGuard<Int>`: the operator applies to the value it refers to (#441)
        if let Some(rest) = title.strip_prefix("binary assignment operation `")
            && let Some((_, ty)) = rest.split_once("cannot be applied to type `")
            && let ty = ty.trim_end_matches('`')
            && ["Guard<", "RefMut<", "Ref<", "inout ", "&mut ", "Box<"].iter().any(|w| ty.contains(w))
        {
            let primary = diag.span.primary_spans().first().copied();
            let target = diag.span.span_labels_raw().iter().map(|(sp, _)| *sp).find(|sp| Some(*sp) != primary).and_then(|sp| self.snippet(sp));
            let op = rest.split('`').next().unwrap_or("+=");
            let example = format!("{}.pointee {op}", target.as_deref().unwrap_or("x"));
            children.push(help(format!("`{ty}` refers to a value: assign to the value through `.pointee` (`{example} …`)")));
        }
        // a nested function that stayed a Rust `fn` item (generic, recursive, …) using a local
        if title == "can't capture dynamic environment in a fn item" {
            diag.messages = vec![(
                DiagMessage::from("this nested function cannot use the enclosing function's locals".to_string()),
                Style::NoStyle,
            )];
            children.push(help(
                "pass the value as a parameter: a generic or recursive nested function, or one with an `inout`, variadic or default-argument parameter, cannot capture".into(),
            ));
        }
        // E0063 for a class's hidden self-pointer field: a memberwise call (`Solo(name: "a")`)
        // to a class, which has no memberwise initializer
        if let Some(ty) = title.strip_prefix("missing field `__rustyswift_self` in initializer of `").and_then(|r| r.strip_suffix('`')) {
            diag.messages = vec![(DiagMessage::from(format!("no initializer of `{ty}` takes these arguments")), Style::NoStyle)];
            let mut span = MultiSpan::new();
            for sp in diag.span.primary_spans() {
                span.push_primary_span(*sp);
                span.push_span_label(*sp, format!("a class has no memberwise initializer: declare `init` in `{ty}`"));
            }
            diag.span = span;
            diag.code = None;
        }
        // E0034: two extensions' members of one name, in Swift's words
        if title == "multiple applicable items in scope"
            && let Some(name) = diag.span.span_labels_raw().iter().find_map(|(_, l)| {
                let l = fmt(l);
                l.strip_prefix("multiple `").and_then(|r| r.strip_suffix("` found")).map(str::to_string)
            })
        {
            diag.messages = vec![(DiagMessage::from(format!("ambiguous use of `{name}`")), Style::NoStyle)];
        }
        // notes that still name what the lowering generated (`rustyswift_rt::Character` in a
        // list of conformances, `__CoreExt_Array_92`, a generated local) are Rust detail
        // (and a class operator's trait, which "no type conforms to" yet, is not a protocol)
        let operator = title.contains("operator `") && title.contains(" cannot be applied to ");
        let children: Vec<Subdiag> = children
            .into_iter()
            .filter_map(|mut c| {
                let m: String = c.messages.iter().map(|(m, _)| fmt(m)).collect();
                if operator && (m == "no type conforms to this protocol yet" || m.contains("protocol operator `") || m.contains("trait operator `")) {
                    return None;
                }
                if !text::has_generated_name(&m) {
                    return Some(c);
                }
                // "the following traits define an item `advanced(by:)`, …:" with one candidate
                // per line: keep the candidates the program declared
                let mut lines = m.lines();
                let head = lines.next()?;
                let items: Vec<&str> = lines.collect();
                if !head.ends_with(':') || items.is_empty() || !items.iter().all(|l| l.trim_start().starts_with("candidate #")) {
                    return None;
                }
                let kept: Vec<&str> = items.into_iter().filter(|l| !text::has_generated_name(l)).collect();
                if kept.is_empty() || text::has_generated_name(head) {
                    return None;
                }
                c.messages = vec![(DiagMessage::from(format!("{head}\n{}", kept.join("\n"))), Style::NoStyle)];
                Some(c)
            })
            .collect();
        diag.children = children;
        diag.suggestions = Suggestions::Enabled(kept);
        diag.args = args;
        Some(diag)
    }

    /// A call to a member whose `where` clause this instantiation does not meet (rustc's "no
    /// method named `same` found for `Pair<Int, String>`" with "the method was found for
    /// `Pair<First, First>`", or an unmet bound of the method), as Swift says it: "instance
    /// method `same()` requires the types `Int` and `String` be equivalent", "instance method
    /// `d()` requires that `NE` conform to `Equatable`".
    fn member_requirement(&self, title: &str, children: &[String], ext_snippet: Option<&str>, diag: &DiagInner) -> Option<String> {
        let primary = diag.span.primary_span()?;
        let local = self.local(primary)?;
        let code = |s: &str| s.split('`').nth(1).map(str::to_string);
        // the type whose generic arguments the call has: from the title
        let actual = title.split(" found for type `").nth(1).or_else(|| title.split(" exists for type `").nth(1)).and_then(|r| r.split('`').next());
        // "no method named `m` found for type `T<A, B>`" + "… was found for `T<P, P>`"
        let (kind, name) = if let Some(rest) = title.strip_prefix("no method named `") {
            ("instance method", rest.split('`').next()?.to_string())
        } else if let Some(rest) = title.strip_prefix("no function or associated item named `").or_else(|| title.strip_prefix("no associated function or constant named `")) {
            let n = rest.split('`').next()?.to_string();
            (if n == "init" || n.starts_with("init(") { "initializer" } else { "static method" }, n)
        } else if let Some(rest) = title.strip_prefix("the method `")
            && (title.contains("but its trait bounds were not satisfied") || title.contains("but its protocol requirements are not met"))
        {
            ("instance method", rest.split('`').next()?.to_string())
        } else {
            ("", String::new())
        };
        let full = |n: &str| self.call_name(n, local);
        if !kind.is_empty() {
            let actual = actual?;
            // a same-type requirement: the instantiation the member is implemented for
            if let Some(found) = children.iter().find_map(|c| c.split(" was found for").nth(1).and_then(code)) {
                let params = self.type_params_of(diag, actual)?;
                let (a, b) = unmet_same_type(&found, actual, &params)?;
                return Some(format!("{kind} `{}` requires the types `{a}` and `{b}` be equivalent", full(&name)));
            }
            // a member of an extension of a standard type (an extension trait): its same-type
            // requirement, read from the extension's source
            if let Some(src) = ext_snippet
                && let Some((h, args)) = split_type_args(actual)
                && let Some((a, b)) = std_same_type(src, &name, &h, &args)
            {
                return Some(format!("{kind} `{}` requires the types `{a}` and `{b}` be equivalent", full(&name)));
            }
            // a conformance requirement: "the following trait bounds were not satisfied: `NE: Hashable`"
            // (in Swift's words by now: "the following protocol requirements are not met:")
            if let Some(bound) = children
                .iter()
                .find_map(|c| c.split_once("bounds were not satisfied").or_else(|| c.split_once("requirements are not met")).map(|(_, rest)| rest))
                .and_then(code)
                && let Some((ty, proto)) = bound.split_once(": ")
            {
                return Some(format!("{kind} `{}` requires that `{ty}` conform to `{proto}`", full(&name)));
            }
            return None;
        }
        // an unmet bound of a method's own `where` clause (E0277, "required by a bound in
        // `Pair::<First, Second>::d`") or of a subscript in a constrained extension
        if let Some(path) = children.iter().find_map(|c| c.strip_prefix("required by a bound in ").and_then(code))
            && let Some((_, m)) = path.rsplit_once("::").or_else(|| path.rsplit_once('.'))
        {
            let conform = children.iter().chain(std::iter::once(&title.to_string())).find_map(|c| {
                let rest = c.split("type `").nth(1)?;
                let (ty, rest) = rest.split_once('`')?;
                let proto = rest.strip_prefix(" does not conform to protocol `")?.split('`').next()?;
                Some((ty.to_string(), proto.to_string()))
            })?;
            let m = text::demangle(m);
            let kind = if m == "init" || m.starts_with("init(") {
                "initializer"
            } else if self.sm.span_to_prev_source(local).is_ok_and(|b| b.trim_end().ends_with('.')) {
                "instance method"
            } else {
                return None;
            };
            return Some(format!("{kind} `{}` requires that `{}` conform to `{}`", self.call_name(&m, local), conform.0, conform.1));
        }
        // `q[0]` where the subscript is implemented for `Pair<First, First>` only: "the trait
        // `SubscriptGet<_>` is not implemented for `Pair<_, String>` but trait
        // `SubscriptGet<Int>` is implemented for `Pair<_, Int>`"
        if title.contains("does not conform to protocol `SubscriptGet") {
            let c = children.iter().find(|c| c.contains("but trait `Subscript"))?;
            let not_for = c.split("type `").nth(1)?.split('`').next()?;
            let is_for = c.split("is implemented for `").nth(1)?.split('`').next()?;
            let (h1, _) = split_type_args(not_for)?;
            let (h2, _) = split_type_args(is_for)?;
            if h1 != h2 {
                return None;
            }
            let e = children.iter().find_map(|c| c.strip_prefix("for that trait implementation, expected `"))?;
            let (want, rest) = e.split_once('`')?;
            let got = rest.strip_prefix(", found `")?.split('`').next()?;
            return Some(format!("subscript requires the types `{want}` and `{got}` be equivalent"));
        }
        None
    }

    /// `same` called as `p.same()` → `same()`, `f(1, y: 2)` → `f(_:y:)`: the member's name with
    /// the argument labels of the call at `name_span`.
    fn call_name(&self, name: &str, name_span: Span) -> String {
        if name.contains('(') {
            return name.to_string();
        }
        let sf = self.sm.lookup_source_file(name_span.hi());
        let Some(src) = sf.src.as_deref() else { return name.to_string() };
        let off = (name_span.hi() - sf.start_pos).0 as usize;
        let rest = src.get(off..).unwrap_or("").trim_start();
        // `Pair<Int, String>(both: 1)`: the span is the type; the arguments follow it
        let Some(args) = rest.strip_prefix('(') else { return name.to_string() };
        let mut depth = 0usize;
        let mut labels = vec![];
        let mut cur = String::new();
        for ch in args.chars() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => {
                    if !cur.trim().is_empty() {
                        labels.push(std::mem::take(&mut cur));
                    }
                    break;
                }
                ')' | ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    labels.push(std::mem::take(&mut cur));
                    continue;
                }
                _ => {}
            }
            cur.push(ch);
        }
        let labels: String = labels
            .iter()
            .map(|a| {
                let a = a.trim_start();
                let id: String = a.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                let after = a[id.len()..].trim_start();
                if !id.is_empty() && after.starts_with(':') && !after.starts_with("::") { format!("{id}:") } else { "_:".to_string() }
            })
            .collect();
        format!("{name}({labels})")
    }

    /// The generic parameter names of the type `ty` (`Pair<Int, String>` → `[First, Second]`),
    /// read from its declaration, which a label of `diag` points at ("method `same` not found
    /// for this struct"); the standard types' from their declarations in Swift.
    fn type_params_of(&self, diag: &DiagInner, ty: &str) -> Option<Vec<String>> {
        let (head, _) = split_type_args(ty)?;
        let std = match head.as_str() {
            "Array" | "Set" => Some(vec!["Element".to_string()]),
            "Dictionary" => Some(vec!["Key".to_string(), "Value".to_string()]),
            "Optional" => Some(vec!["Wrapped".to_string()]),
            _ => None,
        };
        if std.is_some() {
            return std;
        }
        for (sp, _) in diag.span.span_labels_raw() {
            let Some(text) = self.local(*sp).and_then(|l| self.snippet(l)) else { continue };
            let Some(rest) = text.split_whitespace().skip_while(|w| !matches!(*w, "struct" | "class" | "enum")).nth(1).map(|_| text.as_str()) else { continue };
            let Some(after) = rest.split_once(&format!("{head}<")).map(|(_, a)| a) else { continue };
            let inner = after.split('>').next()?;
            return Some(inner.split(',').map(|p| p.split(':').next().unwrap_or("").trim().to_string()).collect());
        }
        None
    }
    /// `"\(x)"` / `print(x)` on a generic `T` fails inside the runtime's autoref-specialised
    /// `Describe<T>` wrapper; say what the user has to do instead.
    fn interpolation_error(&self, diag: &mut DiagInner, fmt: &dyn Fn(&DiagMessage) -> String) -> Option<DiagInner> {
        let title: String = diag.messages.iter().map(|(m, _)| fmt(m)).collect();
        if !title.starts_with("the method `describe` exists for") {
            return None;
        }
        let ty = title.split("Describe<").nth(1)?.split('>').next()?.to_string();
        let mut d = diag.clone();
        d.messages = vec![(DiagMessage::from(format!("cannot print or interpolate a value of type `{ty}`")), Style::NoStyle)];
        let mut span = MultiSpan::new();
        for sp in diag.span.primary_spans() {
            if let Some(l) = self.local(*sp) {
                span.push_primary_span(l);
                span.push_span_label(l, format!("`{ty}` is not known to be `CustomStringConvertible`"));
            }
        }
        d.span = span;
        d.children = vec![help(format!("add a constraint to the generic parameter: `{ty}: CustomStringConvertible`"))];
        d.suggestions = Suggestions::Enabled(vec![]);
        Some(d)
    }

    /// The span itself if it is in a `.swift` file, else its macro call site if that is.
    /// Is the binding at `ms`'s primary span written `var x` (the word before it is `var`)?
    fn declared_var(&self, ms: &MultiSpan) -> bool {
        let Some(sp) = ms.primary_span().and_then(|sp| self.local(sp)) else { return false };
        self.sm.span_to_prev_source(sp).is_ok_and(|before| {
            let before = before.trim_end();
            before.strip_suffix("var").is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    }

    fn local(&self, sp: Span) -> Option<Span> {
        if sp.is_dummy() {
            return None;
        }
        for cand in [sp, sp.source_callsite()] {
            if let FileName::Real(name) = &self.sm.lookup_source_file(cand.lo()).name
                && name.path(RemapPathScopeComponents::DIAGNOSTICS).extension().is_some_and(|e| e == "swift")
            {
                return Some(cand);
            }
        }
        None
    }

    fn rewrite_multispan(&self, ms: &MultiSpan, fmt: &dyn Fn(&DiagMessage) -> String, keep_foreign_primary: bool) -> MultiSpan {
        let mut out = MultiSpan::new();
        for sp in ms.primary_spans() {
            match self.local(*sp) {
                Some(l) => out.push_primary_span(l),
                // A top-level diagnostic that only points into std still needs its message;
                // keep the span when nothing local is left (the renderer copes with it).
                None if keep_foreign_primary && !ms.primary_spans().iter().any(|s| self.local(*s).is_some()) => out.push_primary_span(*sp),
                None => {}
            }
        }
        for (sp, label) in ms.span_labels_raw() {
            let text = fmt(label);
            // ("this method is `ts_unref`": rustc naming the runtime's method that a loop
            // binding's value went through)
            if text.starts_with("this method is `") {
                continue;
            }
            if let Some(l) = self.local(*sp) {
                out.push_span_label(l, rewrite_label(&text));
            }
        }
        for sp in ms.span_context() {
            if let Some(l) = self.local(*sp) {
                out.push_span_context(l);
            }
        }
        out
    }

    /// The name of the protocol whose body holds `sp` (a requirement's declaration): the last
    /// `protocol Name` before it.
    fn enclosing_protocol(&self, sp: Span) -> Option<String> {
        let before = self.sm.span_to_prev_source(sp).ok()?;
        let mut at = before.len();
        while let Some(i) = before[..at].rfind("protocol") {
            at = i;
            let word_start = i == 0 || !before[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            if !word_start {
                continue;
            }
            let rest = before[i + "protocol".len()..].strip_prefix(char::is_whitespace)?;
            let name: String = rest.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            return (!name.is_empty()).then_some(name);
        }
        None
    }

    fn snippet(&self, sp: Span) -> Option<String> {
        self.sm.span_to_snippet(sp).ok()
    }

    /// Text on the same line before `pos`.
    fn line_before(&self, pos: BytePos) -> Option<(String, BytePos)> {
        let sf = self.sm.lookup_source_file(pos);
        let src = sf.src.as_deref()?;
        let off = (pos - sf.start_pos).0 as usize;
        let line_start = src[..off].rfind('\n').map(|i| i + 1).unwrap_or(0);
        Some((src[line_start..off].to_string(), sf.start_pos + BytePos(line_start as u32)))
    }

    /// The local span (from the diagnostic's labels and primary spans) that ends at `hi`,
    /// i.e. the expression a `.method()` suggestion is appended to.
    fn expr_ending_at(&self, diag: &DiagInner, hi: BytePos) -> Option<Span> {
        let mut cands: Vec<Span> = diag.span.primary_spans().to_vec();
        cands.extend(diag.span.span_labels_raw().iter().map(|(s, _)| *s));
        for c in &diag.children {
            cands.extend(c.span.primary_spans().iter().copied());
            cands.extend(c.span.span_labels_raw().iter().map(|(s, _)| *s));
        }
        cands.into_iter().filter(|s| s.hi() == hi && s.lo() < hi).min_by_key(|s| s.hi() - s.lo())
    }

    fn rewrite_suggestion(&self, mut s: CodeSuggestion, diag: &DiagInner, fmt: &dyn Fn(&DiagMessage) -> String) -> Rewritten {
        let msg = fmt(&s.msg);
        let Some(subst) = s.substitutions.first() else { return Rewritten::Drop };
        // a runtime trait's method of the same name, by its fully-qualified Rust path
        if msg.starts_with("you might have meant to call one of the other methods") {
            return Rewritten::Drop;
        }
        if subst.parts.iter().any(|p| self.local(p.span) != Some(p.span)) {
            return Rewritten::Drop;
        }
        let parts = &subst.parts;
        let one = |span: Span, snippet: String| Substitution { parts: vec![SubstitutionPart { span, snippet }] };
        let joined: String = parts.iter().map(|p| p.snippet.as_str()).collect();
        // a fix that writes or names a generated name (`return __p6`)
        if text::has_generated_name(&joined) || text::has_generated_name(&rewrite_message(&msg)) {
            return Rewritten::Drop;
        }
        // a Rust stub for a missing protocol requirement (`fn area(&self) -> f64 { todo!() }`)
        if joined.contains("todo!()") || msg.starts_with("implement the missing item") {
            return Rewritten::Drop;
        }
        // lifetimes (`&'static self`, `+ '_`) have no Swift spelling
        if joined.contains("'static") || joined.contains("'_") || joined.contains("'a") {
            return Rewritten::Drop;
        }

        // `let mut x` → `var x`
        if parts.len() == 1 && parts[0].snippet == "mut " {
            let at = parts[0].span.lo();
            if let Some((before, line_start)) = self.line_before(at) {
                let trimmed = before.trim_end();
                if trimmed.ends_with("let") && !trimmed[..trimmed.len() - 3].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    let lo = line_start + BytePos((trimmed.len() - 3) as u32);
                    let sp = parts[0].span.with_lo(lo).with_hi(lo + BytePos(3));
                    s.substitutions = vec![one(sp, "var".into())];
                    s.msg = DiagMessage::from("change `let` to `var` to make it mutable".to_string());
                    return Rewritten::Keep(s);
                }
            }
            return Rewritten::Help("declare it with `var` to make it mutable".into());
        }
        if joined.contains("&mut self") || joined.contains("&mut Self") {
            return Rewritten::Help("mark the method `mutating` to let it change `self`".into());
        }
        // `f.read_to_string(buf)` where the Rust callee takes `&mut String`: Swift spells the
        // mutable borrow `&buf` at the call; it is never lent implicitly (#427)
        if parts.len() == 1 && parts[0].snippet == "&mut " && parts[0].span.lo() == parts[0].span.hi() {
            let expr = diag
                .span
                .primary_spans()
                .iter()
                .find(|sp| sp.lo() == parts[0].span.lo() && sp.hi() > sp.lo())
                .and_then(|sp| self.snippet(*sp));
            return Rewritten::Help(match expr {
                Some(e) => format!("this function changes it: pass `&{e}` (an `inout` argument)"),
                None => "this function changes it: pass it `inout`, with `&`".into(),
            });
        }
        if joined.contains("mut ") {
            return Rewritten::Help("declare it with `var` to make it mutable".into());
        }

        // `let ref w` in a pattern: Swift has no `ref`; switch over a borrow of the value
        if parts.len() == 1 && parts[0].snippet == "ref " {
            return Rewritten::Help(
                "switch over a borrow (`switch borrow x`, `if case … = borrow x`) so the bindings borrow the payload instead of moving it".into(),
            );
        }

        // `x.clone()` → `copy x`
        if parts.len() == 1 && parts[0].snippet == ".clone()" && parts[0].span.lo() == parts[0].span.hi() {
            return match self.expr_ending_at(diag, parts[0].span.hi()) {
                Some(e) => {
                    let before = self.line_before(e.lo()).map(|(b, _)| b.trim_end().to_string()).unwrap_or_default();
                    // `consume x`: `consume copy x` is no fix; the value is gone either way
                    if before.ends_with("consume") {
                        return Rewritten::Help("use `copy` instead of `consume` to keep the value".into());
                    }
                    // `for x in xs`: loop over a borrow instead of a copy
                    if before.ends_with(" in") && before.trim_start().starts_with("for ") {
                        s.substitutions = vec![one(e.shrink_to_lo(), "borrow ".into())];
                        s.msg = DiagMessage::from("loop over a borrow to keep the collection".to_string());
                        return Rewritten::Keep(s);
                    }
                    s.substitutions = vec![one(e.shrink_to_lo(), "copy ".into())];
                    s.msg = DiagMessage::from(rewrite_message(&msg));
                    Rewritten::Keep(s)
                }
                None => Rewritten::Drop,
            };
        }

        // `x.to_string()` of a borrowed `String` (an element of a Rust iterator, `for (k, v) in
        // map.iter()`) where one is owned → `copy x`
        if parts.len() == 1
            && parts[0].snippet == ".to_string()"
            && diag.span.span_labels_raw().iter().any(|(_, l)| {
                let l = fmt(l);
                l.contains("found `&String`") || l.contains("found `borrowing String`")
            })
            && let Some(e) = self.expr_ending_at(diag, parts[0].span.hi())
        {
            s.substitutions = vec![one(e.shrink_to_lo(), "copy ".into())];
            s.msg = DiagMessage::from("the value is borrowed: copy it".to_string());
            return Rewritten::Keep(s);
        }
        // `x.to_string()` → `String(x)`; `x.into()` / `x.try_into().unwrap()` → `T(x)`
        if parts.len() == 1 && parts[0].span.lo() == parts[0].span.hi() {
            let target = match parts[0].snippet.as_str() {
                ".to_string()" => Some("String".to_string()),
                ".into()" | ".try_into().unwrap()" | ".try_into().expect(\"REASON\")" => last_code_span(&rewrite_message(&msg)),
                _ => None,
            };
            if let Some(t) = target {
                return match self.expr_ending_at(diag, parts[0].span.hi()) {
                    Some(e) => {
                        s.substitutions = vec![Substitution {
                            parts: vec![
                                SubstitutionPart { span: e.shrink_to_lo(), snippet: format!("{t}(") },
                                SubstitutionPart { span: e.shrink_to_hi(), snippet: ")".into() },
                            ],
                        }];
                        s.msg = DiagMessage::from(format!("convert it with `{t}(…)`"));
                        Rewritten::Keep(s)
                    }
                    None => Rewritten::Help(format!("convert it with `{t}(…)`")),
                };
            }
            // `.expect("REASON")` / `.unwrap()` on an Optional → `!`
            if matches!(parts[0].snippet.as_str(), ".expect(\"REASON\")" | ".unwrap()") && msg.contains("Option") {
                s.substitutions = vec![one(parts[0].span, "!".into())];
                s.msg = DiagMessage::from("force-unwrap it with `!` if it can never be `nil`".to_string());
                return Rewritten::Keep(s);
            }
        }

        // `Some(x)` / `Ok(x)` / `Err(x)` wrapping → `.some(x)` / `.success(x)` / `.failure(x)`
        if parts.iter().any(|p| ["Some(", "Ok(", "Err("].iter().any(|w| p.snippet.starts_with(w))) {
            for sub in &mut s.substitutions {
                for p in &mut sub.parts {
                    for (rs, sw) in [("Some(", ".some("), ("Ok(", ".success("), ("Err(", ".failure(")] {
                        if let Some(rest) = p.snippet.strip_prefix(rs) {
                            p.snippet = format!("{sw}{}", rewrite_code(rest));
                            // `.minus` (the Rust path's span is the case name): the wrapper goes
                            // before the dot, `.some(.minus)` (#317)
                            if p.span.lo() == p.span.hi()
                                && p.span.lo() > BytePos(0)
                                && let dot = p.span.with_lo(p.span.lo() - BytePos(1))
                                && self.snippet(dot).as_deref() == Some(".")
                            {
                                p.span = dot.shrink_to_lo();
                            }
                        }
                    }
                }
            }
            s.msg = DiagMessage::from(
                rewrite_message(&msg).replace("`Some`", "`.some`").replace("`Ok`", "`.success`").replace("`Err`", "`.failure`"),
            );
            return if s.substitutions.iter().all(|sub| sub.parts.iter().all(|p| is_rustyswift_snippet(&p.snippet))) {
                Rewritten::Keep(s)
            } else {
                Rewritten::Drop
            };
        }

        // `&xs` (move into an owned parameter) → `borrowing` parameter or `copy xs`
        if parts.len() == 1 && parts[0].snippet == "&" && parts[0].span.lo() == parts[0].span.hi() {
            let expr = diag
                .span
                .span_labels_raw()
                .iter()
                .map(|(s, _)| *s)
                .chain(diag.span.primary_spans().iter().copied())
                .find(|sp| sp.lo() == parts[0].span.lo() && sp.hi() > sp.lo())
                .and_then(|sp| self.snippet(sp));
            // a Rust function that takes `&T` (`serde_json.to_string(x)`): the call needs a borrow
            // (`E0277`: the borrow conforms where the value does not, `s.split(v)` with a
            // value that is not a `String`)
            if diag.code.is_some_and(|c| matches!(c.to_string().as_str(), "E0308" | "E0277")) {
                return Rewritten::Help(match expr {
                    Some(e) => format!("this function takes a borrow: pass `borrow {e}`"),
                    None => "this function takes a borrow: pass `borrow` and the value".into(),
                });
            }
            return Rewritten::Help(match expr {
                Some(e) => format!("if the callee only reads it, declare that parameter `borrowing`; otherwise pass `copy {e}`"),
                None => "if the callee only reads it, declare that parameter `borrowing`".into(),
            });
        }

        // a closure that outlives its function (`thread.spawn { … }`): Swift's capture list
        // gives it its own copy; Rust's `move` keyword does not exist in RustySwift (#427)
        if let Some(rest) = msg.strip_prefix("to force the closure to take ownership of `")
            && let Some((name, _)) = rest.split_once('`')
        {
            return Rewritten::Help(format!("to give the closure its own `{name}`, capture it: `{{ [{name}] in … }}`"));
        }

        // trait-bound suggestions: the insertion point is computed from the Rust generics
        // and can corrupt the rustyswift declaration; say it in words instead.
        if msg.starts_with("consider restricting") || msg.starts_with("consider further restricting") {
            let bound = rewrite_code(joined.trim().trim_start_matches(':').trim_start_matches('+').trim());
            return Rewritten::Help(format!("{}: `{bound}`", rewrite_message(&msg)));
        }

        // anything else: keep it only if, rewritten, it is plausible rustyswift
        let mut renamed = None;
        for sub in &mut s.substitutions {
            for p in &mut sub.parts {
                let r = rewrite_code(&p.snippet);
                // a mangled name (`insert___at`) demangles to `insert(_:at:)`: not a drop-in
                // replacement for the callee, so name it in words
                if r != p.snippet && r.contains(":)") {
                    renamed = Some(r.clone());
                }
                p.snippet = r;
            }
        }
        if let Some(r) = renamed {
            return Rewritten::Help(format!("{}: `{r}`", rewrite_message(&msg)));
        }
        if !s.substitutions.iter().all(|sub| sub.parts.iter().all(|p| is_rustyswift_snippet(&p.snippet))) {
            return Rewritten::Drop;
        }
        s.msg = DiagMessage::from(rewrite_message(&msg));
        Rewritten::Keep(s)
    }
}

enum Rewritten {
    Keep(CodeSuggestion),
    Help(String),
    Drop,
}

/// A rustc error about one of the runtime's helper traits (`SubscriptGet`, `StrPiece`, …) as
/// (message, label, help).
fn runtime_trait_error(title: &str) -> Option<(String, String, Option<String>)> {
    // "type `X` does not conform to protocol `Trait<A>`"
    if let Some(rest) = title.strip_prefix("type `")
        && let Some((ty, rest)) = rest.split_once('`')
        && let Some(proto) = rest.strip_prefix(" does not conform to protocol `").and_then(|r| r.strip_suffix('`'))
    {
        let (name, arg) = match proto.split_once('<') {
            Some((n, a)) => (n, a.strip_suffix('>').unwrap_or(a)),
            None => (proto, ""),
        };
        return match name {
            "SubscriptGet" | "SubscriptSet" => Some((
                format!("cannot subscript a value of type `{ty}` with an argument of type `{arg}`"),
                format!("`{ty}` is not subscripted by `{arg}`"),
                if arg.ends_with('?') {
                    Some("unwrap the optional index first (`if let`, `guard let` or `??`)".to_string())
                } else if matches!(ty, "str" | "String" | "&str" | "&String") && arg.contains("<UInt>") {
                    Some("an integer range in `s[r]` counts characters; `UInt` offsets from Rust methods (`find`, `len`) count bytes: slice by bytes with `s[bytes: r]`, or convert the bounds with `Int(…)` if they count characters".to_string())
                } else {
                    None
                },
            )),
            "StrPiece" => Some((
                format!("`{ty}` is not a `String`"),
                "a `String` is expected here".to_string(),
                Some("convert it with `String(…)` or string interpolation".to_string()),
            )),
            // `a += b`, `a + b` on strings and arrays (the runtime's concatenation traits)
            "SwiftConcat" | "SwiftConcatAssign" => {
                let op = if name == "SwiftConcat" { "+" } else { "+=" };
                let arg = arg.strip_prefix("borrowing ").unwrap_or(arg);
                Some((
                    format!("binary operator `{op}` cannot be applied to operands of type `{ty}` and `{arg}`"),
                    format!("`{ty}` cannot be joined with `{arg}`"),
                    None,
                ))
            }
            "SwiftRepeating" => Some((
                format!("no exact matches in call to initializer of `{ty}`"),
                format!("`{ty}(repeating:count:)` does not take a `{arg}`"),
                None,
            )),
            _ => None,
        };
    }
    // `self.count` in an `extension Sequence` (whose `self` is a `__S: SequenceView`, #372) or a
    // member no collection has in an `extension Collection` (`__C`)
    if let Some(rest) = title.strip_prefix("no method named `")
        && let Some((m, rest)) = rest.split_once('`')
        && let Some(p) = rest.strip_prefix(" found for type parameter `").and_then(|r| r.split_once('`')).map(|(p, _)| p)
        && matches!(p, "__S" | "__C")
    {
        let m = text::demangle(m);
        let m = m.strip_prefix("seq_").unwrap_or(&m);
        let (label, help) = if p == "__S" {
            ("`Self` is any `Sequence`", Some("extend `Collection` (or `Array`) to use collection members".to_string()))
        } else {
            ("`Self` is any `Collection`", None)
        };
        return Some((format!("value of type 'Self' has no member '{m}'"), label.to_string(), help));
    }
    // a member a class's initializer uses but the class does not declare: the initializer is
    // generic over the class's own type (`__S`, `lower/item.rs`)
    if let Some(rest) = title.strip_prefix("no method named `")
        && let Some((m, rest)) = rest.split_once('`')
        && rest.starts_with(" found for type `__S` ")
    {
        let m = text::demangle(m);
        return Some((format!("value of type 'Self' has no member '{m}'"), "`Self` is this class".to_string(), None));
    }
    // `for v in group` over an async sequence: "the method `iter` exists for type `ForIn<X>`, but …"
    if let Some(rest) = title.strip_prefix("the method `iter` exists for type `ForIn<")
        && let Some((ty, _)) = rest.split_once(">`")
    {
        return Some((
            format!("for-in loop requires `{ty}` to conform to `Sequence`"),
            format!("`{ty}` is an asynchronous sequence"),
            Some("did you mean to use `for await`?".to_string()),
        ));
    }
    // `xs.joined(separator:)` over non-strings: the trait bounds of `SwiftJoined`
    // (with the program's own sequences also implementing it, rustc reports the method as missing)
    let array_without_joined = title.starts_with("no method named `joined")
        && title.split("found for type `").nth(1).is_some_and(|r| r.starts_with('[') || r.starts_with("Vec<"));
    if (title.starts_with("the method `joined") && (title.contains("but its trait bounds were not satisfied") || title.contains("but its protocol requirements are not met"))) || array_without_joined {
        let ty = title.split("exists for type `").nth(1).or_else(|| title.split("found for type `").nth(1)).and_then(|r| r.split('`').next()).unwrap_or("the sequence").to_string();
        return Some((
            format!("`joined` needs a sequence of strings; `{ty}` is not one"),
            "the elements are not `String`s".to_string(),
            Some("map the elements to strings first: `.map { String($0) }`".to_string()),
        ));
    }
    None
}

/// `Pair<Int, [String]>` → (`Pair`, [`Int`, `[String]`]); `[Int]` → (`Array`, [`Int`]).
fn split_type_args(ty: &str) -> Option<(String, Vec<String>)> {
    if let Some(inner) = ty.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        return Some(match top_level_split(inner, ':').as_slice() {
            [k, v] => ("Dictionary".into(), vec![k.clone(), v.clone()]),
            _ => ("Array".into(), vec![inner.to_string()]),
        });
    }
    let (head, rest) = ty.split_once('<')?;
    let inner = rest.strip_suffix('>')?;
    Some((head.to_string(), top_level_split(inner, ',')))
}

fn top_level_split(s: &str, sep: char) -> Vec<String> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in s.chars() {
        match ch {
            '<' | '[' | '(' => depth += 1,
            '>' | ']' | ')' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    out.push(cur.trim().to_string());
    out
}

/// `extension Array { func total() -> Int where Element == Int { … } }` (or the requirement on
/// the extension) called on a `[String]`: (`String`, `Int`).
fn std_same_type(src: &str, member: &str, head: &str, args: &[String]) -> Option<(String, String)> {
    let params: &[&str] = match head {
        "Array" | "Set" => &["Element"],
        "Dictionary" => &["Key", "Value"],
        "Optional" => &["Wrapped"],
        _ => return None,
    };
    let head_where = src.split('{').next().unwrap_or("");
    let decl = src.match_indices(&format!("func {member}")).map(|(i, _)| &src[i + 5 + member.len()..]).find(|r| r.starts_with(|c: char| !c.is_alphanumeric() && c != '_'));
    let sig = decl.map(|d| d.split('{').next().unwrap_or("")).unwrap_or("");
    for clause in [sig, head_where] {
        let Some((_, reqs)) = clause.split_once(" where ") else { continue };
        for r in top_level_split(reqs, ',') {
            let Some((l, rr)) = r.split_once("==") else { continue };
            let (l, rr) = (l.trim(), rr.trim());
            let (p, want) = if params.contains(&l) { (l, rr) } else if params.contains(&rr) { (rr, l) } else { continue };
            let got = &args[params.iter().position(|q| *q == p)?];
            if got != want {
                return Some((got.clone(), want.to_string()));
            }
        }
    }
    None
}

/// The first two types a same-type requirement wants equal: `found` is the instantiation a
/// member is implemented for (`Pair<First, First>`, `Pair<Int, Second>`), `actual` the
/// receiver's (`Pair<Int, String>`), `params` the type's parameter names.
fn unmet_same_type(found: &str, actual: &str, params: &[String]) -> Option<(String, String)> {
    let (h1, want) = split_type_args(found)?;
    let (h2, got) = split_type_args(actual)?;
    if h1 != h2 || want.len() != got.len() {
        return None;
    }
    let mut bound: Vec<(&str, &str)> = vec![];
    for (w, g) in want.iter().zip(&got) {
        if params.iter().any(|p| p == w) {
            match bound.iter().find(|(p, _)| p == w) {
                Some((_, prev)) if prev != g => return Some((prev.to_string(), g.clone())),
                Some(_) => {}
                None => bound.push((w, g)),
            }
        } else if w != g {
            return Some((g.clone(), w.clone()));
        }
    }
    None
}

/// Where `name` first occurs in `text` as a whole word (after the declaration's keyword).
fn word_at(text: &str, name: &str) -> Option<usize> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut from = 0;
    while let Some(i) = text[from..].find(name) {
        let at = from + i;
        let before = text[..at].chars().next_back();
        let after = text[at + name.len()..].chars().next();
        if !before.is_some_and(is_word) && !after.is_some_and(is_word) {
            return Some(at);
        }
        from = at + name.len();
    }
    None
}

/// The type a declaration's head names: `Sq` in `struct Sq`, `public final class Box<T>`,
/// `extension Sq`.
fn decl_name(decl: &str) -> Option<String> {
    let mut words = decl.split(|c: char| c.is_whitespace() || c == '<' || c == ':' || c == '{');
    words.find(|w| matches!(*w, "struct" | "class" | "enum" | "actor" | "extension"))?;
    let name = words.find(|w| !w.is_empty())?;
    name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.').then(|| name.to_string())
}

fn help(msg: String) -> Subdiag {
    Subdiag { level: Sublevel::Help, messages: vec![(DiagMessage::from(msg), Style::NoStyle)], span: MultiSpan::new() }
}

/// Rewrite a styled message. Parts are joined first, because rustc splits types across
/// highlighted parts (`Vec<` + `i64` + `>`); if nothing changes the original styling is kept.
fn rewrite_parts(parts: &[(DiagMessage, Style)], fmt: &dyn Fn(&DiagMessage) -> String) -> Vec<(DiagMessage, Style)> {
    let joined: String = parts.iter().map(|(m, _)| fmt(m)).collect();
    let rewritten = rewrite_message(&joined);
    if rewritten == joined && parts.iter().all(|(m, _)| matches!(m, DiagMessage::Str(_))) {
        return parts.to_vec();
    }
    vec![(DiagMessage::from(rewritten), Style::NoStyle)]
}

fn last_code_span(msg: &str) -> Option<String> {
    let end = msg.rfind('`')?;
    let start = msg[..end].rfind('`')?;
    Some(msg[start + 1..end].to_string()).filter(|s| !s.is_empty())
}

/// Reject snippets that are Rust syntax with no rustyswift equivalent.
pub fn is_rustyswift_snippet(s: &str) -> bool {
    const RUST_ONLY: &[&str] = &[
        "::", "&", "mut ", ".clone()", "Box", ".unwrap", ".expect(", ".into()", ".to_string()", ".to_owned()", ".iter()", ".as_", "impl ", "dyn ", "fn ",
        "pub ", "#[", "!(", "|", "'", "match ", "where ", "Some(", "None", "Ok(", "Err(", " as ", ";", "=>", "let ", "derive", "vec!", "println!",
        "format!", ".len()",
    ];
    !matches!(s.trim(), "?" | "*") && !RUST_ONLY.iter().any(|r| s.contains(r))
}

/// rustc's closing count of warnings: `Some((head, n))` for "N warning(s) emitted" (no head) or
/// "aborting due to …; N warning(s) emitted" (the head before `; `).
fn closing_count(text: &str) -> Option<(Option<&str>, usize)> {
    let (head, tail) = match text.rsplit_once("; ") {
        Some((h, t)) => (Some(h), t),
        None => (None, text),
    };
    let n = tail.strip_suffix(" warnings emitted").or_else(|| tail.strip_suffix(" warning emitted"))?;
    Some((head, n.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_filter() {
        assert!(is_rustyswift_snippet("_x"));
        assert!(is_rustyswift_snippet("(/* Int */)"));
        assert!(is_rustyswift_snippet(".some(5)"));
        assert!(!is_rustyswift_snippet("Box::new("));
        assert!(!is_rustyswift_snippet("&xs"));
        assert!(!is_rustyswift_snippet("mut "));
        assert!(!is_rustyswift_snippet("x.clone()"));
        assert!(!is_rustyswift_snippet("Some(5)"));
    }

    #[test]
    fn last_code() {
        assert_eq!(last_code_span("you can convert a `UInt8` to an `Int32`").as_deref(), Some("Int32"));
        assert_eq!(last_code_span("nothing"), None);
    }
}

/// The help for "cannot find type `Date`" and other Foundation types.
#[inline(never)]
fn foundation_type_help(title: &str) -> Option<String> {
    // `exit(1)`, `sleep(2)`: Glibc/Foundation functions
    if let Some(f) = title.strip_prefix("cannot find function `").and_then(|t| t.split('`').next()) {
        return Some(match f {
            "exit" => "`exit` comes from Foundation (or Glibc), which rustyswift does not include; use Rust's `std.process.exit(code)`".into(),
            "sleep" | "usleep" => format!("`{f}` comes from Foundation (or Glibc), which rustyswift does not include; use `try await Task.sleep(nanoseconds:)` or Rust's `std.thread.sleep`"),
            "arc4random" | "arc4random_uniform" => format!("`{f}` comes from Foundation (or Glibc), which rustyswift does not include; use `Int.random(in:)`"),
            _ => return None,
        });
    }
    let n = title.strip_prefix("cannot find type `").or_else(|| title.strip_prefix("use of undeclared type `"))?.split('`').next()?;
    let alt = foundation_type_alternative(n)?;
    Some(format!("`{n}` is Foundation, which rustyswift does not include; {alt}"))
}

/// What to use instead of a Foundation type that a program names, or `None` for any other name.
fn foundation_type_alternative(n: &str) -> Option<&'static str> {
    Some(match n {
        "Date" | "TimeInterval" => "measure time with Rust's `std.time` (`import std.time.Instant`, `SystemTime`)",
        "DateFormatter" | "ISO8601DateFormatter" | "Calendar" | "DateComponents" | "TimeZone" => {
            "format dates and use calendars through a Rust date crate (such as `chrono`) as a dependency (rustyswift.toml)"
        }
        "CharacterSet" => "test characters with `Character` properties (`c.isLetter`, `c.isUppercase`, `c.isWhitespace`)",
        "URL" | "URLComponents" => "use Rust's `std.path` (`import std.path.PathBuf`) for file paths, or a URL crate (such as `url`) as a dependency for web addresses",
        "FileManager" | "FileHandle" => "use Rust's `std.fs` and `std.path` (`import std.path.PathBuf`)",
        "Data" => "use `[UInt8]`",
        "UUID" | "NumberFormatter" | "JSONEncoder" | "JSONDecoder" | "PropertyListEncoder" | "PropertyListDecoder" | "NSRegularExpression" | "Scanner" | "UserDefaults" | "Bundle" | "NotificationCenter" => {
            "use a Rust crate as a dependency (rustyswift.toml), or the standard library"
        }
        "ProcessInfo" => "use Rust's `std.env` and `std.process`",
        "DispatchQueue" | "DispatchGroup" | "DispatchSemaphore" | "OperationQueue" | "Timer" | "Thread" | "NSLock" => "use Swift concurrency (`Task`, `actor`, `async let`) or Rust's `std.sync`",
        "NSString" | "NSNumber" | "NSArray" | "NSDictionary" | "NSObject" | "NSError" => "use the Swift types (`String`, `Int`, `[T]`, `[K: V]`, `Error`)",
        _ => return None,
    })
}

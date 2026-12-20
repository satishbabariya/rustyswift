//! Recursive `async` functions (`docs/DESIGN.md`, "Concurrency", §1.1).
//!
//! An `async fn`'s future holds the futures of the calls it awaits, so a function that awaits
//! itself, directly or through other functions, would be infinitely large: rustc rejects it
//! ("recursion in an async fn requires boxing"). Swift allows it. Each awaited call of a
//! function the lowering resolved is recorded as an edge of a call graph (caller → callee, by
//! owner type and mangled name). Once every body is lowered, the calls inside a cycle of that
//! graph (a strongly connected component, or a function calling itself) are boxed:
//! `Box::pin(f(n - 1)).await`. Every other call stays `f(x).await`, so code without async
//! recursion lowers as before.

use crate::fx::{HashMap, HashSet};
use rustc_ast as r;

use super::Lcx;

/// A function in the call graph: the type that declares it (empty for a free function) and its
/// mangled name.
pub type AsyncKey = (String, String);

impl Lcx<'_> {
    /// Records the awaited call `c` of `callees` (the functions it may call) from the function
    /// being lowered.
    pub(super) fn record_async_call(&mut self, c: &r::Expr) {
        let callees = std::mem::take(&mut self.async_callees);
        if callees.is_empty() {
            return;
        }
        // the enclosing function (a closure or task body inside it counts as the function: an
        // awaited closure's future is part of the function's)
        let Some(caller) = self.fns.iter().rev().find_map(|f| f.async_key.clone()) else { return };
        for callee in callees {
            self.async_edges.push((caller.clone(), callee, c.span));
        }
    }

    /// Boxes the awaited calls inside a cycle of the call graph (see the module docs).
    pub(super) fn box_recursive_awaits(&mut self, items: &mut [Box<r::Item>]) {
        let edges = std::mem::take(&mut self.async_edges);
        if edges.is_empty() {
            return;
        }
        let mut graph: HashMap<&AsyncKey, Vec<&AsyncKey>> = HashMap::default();
        for (a, b, _) in &edges {
            graph.entry(a).or_default().push(b);
        }
        let comp = scc(&graph);
        let spans: HashSet<rustc_span::Span> = edges
            .iter()
            .filter(|(a, b, _)| a == b || comp.get(a).is_some_and(|ca| comp.get(b) == Some(ca)))
            .map(|(_, _, sp)| *sp)
            .collect();
        if spans.is_empty() {
            return;
        }
        let mut v = BoxAwaits { spans, rb: &self.rb };
        for it in items.iter_mut() {
            r::mut_visit::MutVisitor::visit_item(&mut v, it);
        }
    }
}

/// The strongly connected component of each node with an edge (Tarjan's algorithm), as the
/// component's number.
fn scc<'k>(graph: &HashMap<&'k AsyncKey, Vec<&'k AsyncKey>>) -> HashMap<&'k AsyncKey, usize> {
    struct St<'k, 'g> {
        graph: &'g HashMap<&'k AsyncKey, Vec<&'k AsyncKey>>,
        index: HashMap<&'k AsyncKey, usize>,
        low: HashMap<&'k AsyncKey, usize>,
        stack: Vec<&'k AsyncKey>,
        on: HashSet<&'k AsyncKey>,
        comp: HashMap<&'k AsyncKey, usize>,
        next: usize,
        ncomp: usize,
    }
    fn visit<'k>(s: &mut St<'k, '_>, v: &'k AsyncKey) {
        s.index.insert(v, s.next);
        s.low.insert(v, s.next);
        s.next += 1;
        s.stack.push(v);
        s.on.insert(v);
        let succ: Vec<&'k AsyncKey> = s.graph.get(v).cloned().unwrap_or_default();
        for w in succ {
            if !s.index.contains_key(w) {
                visit(s, w);
                let lw = s.low[w];
                let lv = s.low.get_mut(v).unwrap();
                *lv = (*lv).min(lw);
            } else if s.on.contains(w) {
                let iw = s.index[w];
                let lv = s.low.get_mut(v).unwrap();
                *lv = (*lv).min(iw);
            }
        }
        if s.low[v] == s.index[v] {
            while let Some(w) = s.stack.pop() {
                s.on.remove(w);
                s.comp.insert(w, s.ncomp);
                if w == v {
                    break;
                }
            }
            s.ncomp += 1;
        }
    }
    let mut s = St { graph, index: HashMap::default(), low: HashMap::default(), stack: vec![], on: HashSet::default(), comp: HashMap::default(), next: 0, ncomp: 0 };
    let mut nodes: Vec<&AsyncKey> = graph.keys().copied().collect();
    nodes.sort();
    for v in nodes {
        if !s.index.contains_key(v) {
            visit(&mut s, v);
        }
    }
    s.comp
}

/// `f(x).await` → `::std::boxed::Box::pin(f(x)).await` for the recorded calls.
struct BoxAwaits<'a> {
    spans: HashSet<rustc_span::Span>,
    rb: &'a crate::rb::Rb,
}

impl r::mut_visit::MutVisitor for BoxAwaits<'_> {
    fn visit_expr(&mut self, e: &mut r::Expr) {
        r::mut_visit::walk_expr(self, e);
        if let r::ExprKind::Await(inner, _) = &mut e.kind
            && self.spans.contains(&inner.span)
        {
            let sp = inner.span;
            let call = std::mem::replace(inner, self.rb.unit(sp));
            *inner = self.rb.call_global(&["std", "boxed", "Box", "pin"], thin_vec::thin_vec![call], sp);
        }
    }
}

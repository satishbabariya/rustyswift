// binary-trees: allocate and walk many short-lived trees (Benchmarks Game), with Rc nodes like
// a Swift class.
use std::rc::Rc;

struct Node {
    left: Option<Rc<Node>>,
    right: Option<Rc<Node>>,
}

impl Node {
    fn check(&self) -> i64 {
        match (&self.left, &self.right) {
            (Some(l), Some(r)) => 1 + l.check() + r.check(),
            _ => 1,
        }
    }
}

fn tree(depth: i64) -> Rc<Node> {
    if depth == 0 {
        return Rc::new(Node { left: None, right: None });
    }
    Rc::new(Node { left: Some(tree(depth - 1)), right: Some(tree(depth - 1)) })
}

fn main() {
    let max_depth = 18;
    let stretch = max_depth + 1;
    println!("stretch tree of depth {stretch}\t check: {}", tree(stretch).check());
    let long_lived = tree(max_depth);
    let mut depth = 4;
    while depth <= max_depth {
        let iterations = 1 << (max_depth - depth + 4);
        let mut check = 0;
        for _ in 0..iterations {
            check += tree(depth).check();
        }
        println!("{iterations}\t trees of depth {depth}\t check: {check}");
        depth += 2;
    }
    println!("long lived tree of depth {max_depth}\t check: {}", long_lived.check());
}

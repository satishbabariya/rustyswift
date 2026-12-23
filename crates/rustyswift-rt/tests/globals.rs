//! `Global<T>`, the cell of a top-level variable that functions use (#220).
//!
//! The first global initialized claims the process's main thread, so everything runs in one
//! test, on one thread (the trap cases are caught with `catch_unwind`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::cell::Cell;

use rustyswift_rt::Global;

fn trap(f: impl FnOnce()) -> String {
    let e = catch_unwind(AssertUnwindSafe(f)).expect_err("expected a trap");
    e.downcast_ref::<String>().cloned().unwrap_or_default()
}

fn ten() -> i64 {
    10
}

struct Noisy(Rc<Cell<u32>>);
impl Drop for Noisy {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn globals() {
    std::panic::set_hook(Box::new(|_| {}));

    // an eager global: used before its declaration ran, then initialized once
    let g: Global<i64> = Global::new();
    assert!(trap(|| _ = g.get("g")).contains("global variable 'g' used before its declaration ran"));
    g.init("g", 1);
    assert_eq!(g.get("g"), 1);
    assert!(trap(|| g.init("g", 2)).contains("initialized twice"));

    // reads copy out: a read followed by a modification in one expression does not conflict
    let v = g.get("g") + g.modify("g", |p| {
        *p += 1;
        5
    });
    assert_eq!((v, g.get("g")), (6, 2));
    g.set("g", 7);
    assert_eq!(g.replace("g", 8), 7);
    assert_eq!(g.read("g", |p| *p * 2), 16);

    // a read during a modification (`addTotal(&total)` reading `total`) traps
    let msg = trap(|| g.modify("g", |_| _ = g.get("g")));
    assert!(msg.contains("Simultaneous accesses to g, but modification requires exclusive access"), "{msg}");
    assert!(msg.contains("Previous access (a modification), current access (a read)"), "{msg}");
    // as does a modification during a read
    let msg = trap(|| g.read("g", |_| g.set("g", 0)));
    assert!(msg.contains("Previous access (a read), current access (a modification)"), "{msg}");
    // the cell is usable again after a trap was caught
    assert_eq!(g.get("g"), 8);

    // a lazy global: initialized on first use, once
    let l: Global<i64> = Global::lazy(ten);
    l.modify("l", |p| *p += 1);
    assert_eq!(l.get("l"), 11);

    // a value replaced by an assignment is dropped; the last one is never dropped
    let drops = Rc::new(Cell::new(0));
    let n: Global<Noisy> = Global::new();
    n.init("n", Noisy(drops.clone()));
    n.set("n", Noisy(drops.clone()));
    assert_eq!(drops.get(), 1);
    #[allow(clippy::drop_non_drop)] // a `Global` never drops its value; the test checks that
    drop(n);
    assert_eq!(drops.get(), 1);

    // another thread that uses a global traps (its thread-local copy is not initialized)
    #[cfg(not(feature = "mt"))]
    let msg = std::thread::spawn(|| {
        let e: Global<i64> = Global::new();
        let l: Global<i64> = Global::lazy(ten);
        (trap(|| _ = e.get("e")), trap(|| _ = l.get("l")), trap(|| e.init("e", 1)))
    })
    .join()
    .unwrap();
    #[cfg(not(feature = "mt"))]
    for m in [msg.0, msg.1, msg.2] {
        assert!(m.contains("used from a thread other than the main thread"), "{m}");
    }

    // the threaded runtime (`--threads N`): one shared cell for a `Send + Sync` value, which every
    // thread uses; a value of another type stays with the thread that set it
    #[cfg(feature = "mt")]
    {
        static S: Global<i64> = Global::new();
        static K: Global<Rc<i64>> = Global::lazy(|| Rc::new(1));
        S.init("s", 1);
        assert_eq!(*K.get("k"), 1);
        let (s, k) = std::thread::spawn(|| {
            S.modify("s", |p| *p += 1);
            (S.get("s"), trap(|| _ = K.get("k")))
        })
        .join()
        .unwrap();
        assert_eq!((s, S.get("s")), (2, 2));
        assert!(k.contains("used from a thread other than the main thread"), "{k}");
    }
}

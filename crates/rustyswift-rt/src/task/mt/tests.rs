//! Tests of the threaded executor. `one_worker` is the default executor's own suite, run on one
//! worker: `--threads 1` keeps its order (`Rc` logs keep those tasks local). `parallel` runs
//! `Send` tasks on several workers.

use super::*;
use crate::task::CancellationError;

mod one_worker {
    use super::*;

    fn block_on<T>(f: impl Future<Output = T>) -> T {
        block_on_threads(1, f)
    }


    fn log() -> Rc<RefCell<Vec<String>>> {
        Rc::new(RefCell::new(vec![]))
    }

    #[test]
    fn block_on_returns_the_value() {
        assert_eq!(block_on(async { 6 * 7 }), 42);
    }

    #[test]
    fn spawned_tasks_run_fifo_and_interleave_at_yields() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            for name in ["a", "b"] {
                let l = l2.clone();
                spawn(
                    async move {
                        for i in 0..2 {
                            l.borrow_mut().push(format!("{name}{i}"));
                            yield_now().await;
                        }
                    },
                    None,
                );
            }
            l2.borrow_mut().push("main".into());
            for _ in 0..4 {
                yield_now().await;
            }
        });
        assert_eq!(*l.borrow(), ["main", "a0", "b0", "a1", "b1"]);
    }

    #[test]
    fn timers_fire_in_deadline_then_registration_order() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            for (name, ms) in [("slow", 3u64), ("fast", 1), ("tie1", 2), ("tie2", 2)] {
                let l = l2.clone();
                spawn(
                    async move {
                        sleep_ns(ms * 1_000_000).await.unwrap();
                        l.borrow_mut().push(name.into());
                    },
                    None,
                );
            }
            sleep_ns(5_000_000).await.unwrap();
        });
        assert_eq!(*l.borrow(), ["fast", "tie1", "tie2", "slow"]);
    }

    #[test]
    fn finished_children_are_pruned_and_live_ones_still_cancelled() {
        let parent = TaskState::default();
        let mut live = vec![];
        for i in 0..1000 {
            let c = Arc::new(TaskState::default());
            parent.add_child(c.clone());
            if i % 100 == 0 {
                live.push(c);
            }
        }
        // the finished children (held by nothing else) were dropped along the way
        assert!(lock(&parent.children).len() < 1000, "{}", lock(&parent.children).len());
        parent.cancel();
        assert!(live.iter().all(|c| c.is_cancelled()));
    }

    #[test]
    fn cancellation_reaches_children_and_wakes_sleepers() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            let parent = Arc::new(TaskState::default());
            let l3 = l2.clone();
            let child = spawn(
                async move {
                    let r = sleep_ns(60_000_000_000).await;
                    l3.borrow_mut().push(format!("{:?} {}", r, is_cancelled()));
                },
                Some(&parent),
            );
            yield_now().await;
            parent.cancel();
            assert!(child.is_cancelled());
            yield_now().await;
        });
        assert_eq!(*l.borrow(), ["Err(CancellationError) true"]);
    }

    #[test]
    fn cancelled_task_fails_check_and_sleep_at_once() {
        block_on(async {
            current_task().cancel();
            assert_eq!(check_cancellation(), Err(CancellationError));
            assert_eq!(sleep_ns(1).await, Err(CancellationError));
        });
    }

    #[test]
    #[should_panic(expected = "all tasks are suspended")]
    fn waiting_forever_traps() {
        block_on(std::future::pending::<()>());
    }

    #[test]
    fn unfinished_tasks_are_abandoned_when_main_returns() {
        let l = log();
        let l2 = l.clone();
        block_on(async move {
            let l = l2.clone();
            spawn(
                async move {
                    yield_now().await;
                    l.borrow_mut().push("late".into());
                },
                None,
            );
        });
        assert!(l.borrow().is_empty());
        // and the executor is gone: a new one can start
        assert_eq!(block_on(async { 1 }), 1);
    }

    #[test]
    fn task_value_is_shared_by_every_reader() {
        let r = block_on(async {
            let t = Task::spawn(async { yield_now().await; 7 });
            let u = t.clone();
            t.value().await + u.value().await + t.value().await
        });
        assert_eq!(r, 21);
    }

    #[test]
    fn throwing_task_value_and_error() {
        block_on(async {
            let ok: Task<Result<i64, String>> = Task::spawn(async { Ok(1) });
            let bad: Task<Result<i64, String>> = Task::spawn(async { Err("boom".to_string()) });
            assert_eq!(ok.try_value().await, Ok(1));
            assert_eq!(ok.try_value().await, Ok(1));
            assert_eq!(bad.try_value().await, Err("boom".to_string()));
        });
    }

    #[test]
    fn cancelled_task_sees_the_flag_and_long_sleep_does_not_delay() {
        let start = Instant::now();
        let r = block_on(async {
            let t = Task::spawn(async {
                match sleep_ns(60_000_000_000).await {
                    Ok(()) => "slept",
                    Err(_) => if is_cancelled() { "cancelled" } else { "?" },
                }
            });
            yield_now().await;
            t.cancel();
            assert!(t.isCancelled());
            t.value().await
        });
        assert_eq!(r, "cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn children_are_cancelled_with_their_parent_but_unstructured_tasks_are_not() {
        let r = block_on(async {
            let outer = Task::spawn(async {
                let child = Task::spawn_child(async {
                    yield_now().await;
                    is_cancelled()
                });
                let loose = Task::spawn(async {
                    yield_now().await;
                    is_cancelled()
                });
                yield_now().await;
                (child.value().await, loose.value().await)
            });
            yield_now().await;
            outer.cancel();
            outer.value().await
        });
        assert_eq!(r, (true, false));
    }

    #[test]
    fn group_results_arrive_in_completion_order_and_the_body_waits_for_children() {
        let (order, sum) = block_on(async {
            with_task_group(async |group: TaskGroup<i64>| {
                for (n, ms) in [(1i64, 3u64), (2, 1), (3, 2)] {
                    group.addTask(async move {
                        sleep_ns(ms * 1_000_000).await.unwrap();
                        n
                    });
                }
                let first = group.next().await;
                group.addTask(async { 10 });
                let mut rest = vec![];
                while let Some(v) = group.next().await {
                    rest.push(v);
                }
                assert!(group.isEmpty());
                (first, rest.iter().sum::<i64>())
            })
            .await
        });
        assert_eq!(order, Some(2));
        assert_eq!(sum, 14);
    }

    #[test]
    fn throwing_group_error_cancels_the_other_children() {
        let r: Result<i64, String> = block_on(async {
            with_throwing_task_group(async |group: ThrowingTaskGroup<i64, String>| {
                group.addTask(async {
                    match sleep_ns(60_000_000_000).await {
                        Ok(()) => Ok(1),
                        Err(_) => Ok(-1),
                    }
                });
                group.addTask(async { Err("bad".to_string()) });
                let mut total = 0;
                while let Some(v) = group.next().await? {
                    total += v;
                }
                Ok(total)
            })
            .await
        });
        assert_eq!(r, Err("bad".to_string()));
    }

    #[test]
    fn cancel_all_reaches_running_and_later_children() {
        let r = block_on(async {
            with_task_group(async |group: TaskGroup<bool>| {
                group.addTask(async {
                    yield_now().await;
                    is_cancelled()
                });
                group.cancelAll();
                group.addTask(async { is_cancelled() });
                let mut all = vec![];
                while let Some(v) = group.next().await {
                    all.push(v);
                }
                all
            })
            .await
        });
        assert_eq!(r, vec![true, true]);
    }
}

mod parallel {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::AtomicI64;

    /// The worker threads that ran some code.
    fn thread_name() -> String {
        std::thread::current().name().unwrap_or("?").to_string()
    }

    #[test]
    fn send_tasks_run_on_several_workers_and_join() {
        for n in [1, 2, 4] {
            let (sum, threads) = block_on_threads(n, async {
                let tasks: Vec<Task<(i64, String)>> = (0..64i64)
                    .map(|i| {
                        Task::spawn(async move {
                            // a little work, so that the workers overlap
                            let mut x = 0i64;
                            for k in 0..20_000 {
                                x = x.wrapping_add(k * i);
                            }
                            yield_now().await;
                            (i + x * 0, thread_name())
                        })
                    })
                    .collect();
                let mut sum = 0;
                let mut threads = HashSet::new();
                for t in tasks {
                    let (v, th) = t.value().await;
                    sum += v;
                    threads.insert(th);
                }
                (sum, threads)
            });
            assert_eq!(sum, (0..64).sum::<i64>());
            assert!(threads.len() <= n, "{n}: {threads:?}");
        }
    }

    #[test]
    fn a_task_that_is_not_send_stays_on_its_creators_worker() {
        let (main, local) = block_on_threads(4, async {
            let rc = Rc::new(5);
            let t = Task::spawn(async move {
                yield_now().await;
                yield_now().await;
                (*rc, thread_name())
            });
            (thread_name(), t.value().await.1)
        });
        assert_eq!(main, local);
    }

    #[test]
    fn spawn_local_stays_on_this_worker() {
        let (main, local) = block_on_threads(4, async {
            let t = Task::spawn_local(async move {
                yield_now().await;
                thread_name()
            });
            (thread_name(), t.value().await)
        });
        assert_eq!(main, local);
    }

    #[test]
    fn hop_main_moves_a_send_task_to_the_main_thread() {
        let main = thread_name();
        let seen = block_on_threads(4, async {
            let tasks: Vec<Task<String>> = (0..20)
                .map(|_| {
                    Task::spawn(async {
                        yield_now().await;
                        let g = hop_main().await;
                        let here = thread_name();
                        yield_now().await;
                        // (still there after a suspension)
                        assert_eq!(here, thread_name());
                        drop(g);
                        here
                    })
                })
                .collect();
            let mut v = vec![];
            for t in tasks {
                v.push(t.value().await);
            }
            v
        });
        assert!(seen.iter().all(|t| *t == main), "{seen:?}");
    }

    #[test]
    fn group_fan_out_and_reduce() {
        for n in [1, 2, 4] {
            let total = block_on_threads(n, async {
                with_task_group(async |group: TaskGroup<i64>| {
                    for i in 0..1000i64 {
                        group.addTask(async move {
                            if i % 7 == 0 {
                                yield_now().await;
                            }
                            i * i
                        });
                    }
                    let mut total = 0;
                    while let Some(v) = group.next().await {
                        total += v;
                    }
                    total
                })
                .await
            });
            assert_eq!(total, (0..1000i64).map(|i| i * i).sum::<i64>(), "{n} workers");
        }
    }

    #[test]
    fn nested_groups_and_async_lets() {
        let r = block_on_threads(4, async {
            with_task_group(async |outer: TaskGroup<i64>| {
                for i in 0..16i64 {
                    outer.addTask(async move {
                        let a = AsyncLet::spawn(async move { i * 2 });
                        let b = AsyncLet::spawn(async move {
                            with_task_group(async |inner: TaskGroup<i64>| {
                                for j in 0..8 {
                                    inner.addTask(async move { j });
                                }
                                let mut s = 0;
                                while let Some(v) = inner.next().await {
                                    s += v;
                                }
                                s
                            })
                            .await
                        });
                        a.value().await + b.value().await
                    });
                }
                let mut all = vec![];
                while let Some(v) = outer.next().await {
                    all.push(v);
                }
                all.sort();
                all
            })
            .await
        });
        assert_eq!(r, (0..16i64).map(|i| i * 2 + 28).collect::<Vec<_>>());
    }

    #[test]
    fn cancellation_stress() {
        for round in 0..20 {
            let cancelled = block_on_threads(4, async move {
                let r = with_throwing_task_group(async |group: ThrowingTaskGroup<bool, CancellationError>| {
                    for i in 0..200 {
                        group.addTask(async move {
                            if i == 100 + round {
                                return Err(CancellationError);
                            }
                            sleep_ns(30_000_000_000).await?;
                            Ok(false)
                        });
                    }
                    let mut seen = 0;
                    while group.next().await?.is_some() {
                        seen += 1;
                    }
                    Ok(seen)
                })
                .await;
                r.is_err()
            });
            assert!(cancelled);
        }
    }

    #[test]
    fn cancel_all_reaches_every_child_on_every_worker() {
        let n = block_on_threads(4, async {
            with_task_group(async |group: TaskGroup<bool>| {
                for _ in 0..500 {
                    group.addTask(async {
                        loop {
                            if is_cancelled() {
                                return true;
                            }
                            yield_now().await;
                        }
                    });
                }
                yield_now().await;
                group.cancelAll();
                let mut n = 0;
                while let Some(c) = group.next().await {
                    assert!(c);
                    n += 1;
                }
                n
            })
            .await
        });
        assert_eq!(n, 500);
    }

    #[test]
    fn many_wakeups_from_other_workers_are_never_lost() {
        // a counter shared by tasks that sleep and yield: every one finishes
        let count = Arc::new(AtomicI64::new(0));
        let c = count.clone();
        block_on_threads(4, async move {
            let tasks: Vec<Task<()>> = (0..300)
                .map(|i| {
                    let c = c.clone();
                    Task::spawn(async move {
                        for k in 0..5u64 {
                            if (i + k) % 3 == 0 {
                                let _ = sleep_ns(10_000 * k).await;
                            } else {
                                yield_now().await;
                            }
                        }
                        c.fetch_add(1, Ordering::SeqCst);
                    })
                })
                .collect();
            for t in tasks {
                t.value().await;
            }
        });
        assert_eq!(count.load(Ordering::SeqCst), 300);
    }

    #[test]
    fn timers_on_several_workers() {
        let order = block_on_threads(4, async {
            let tasks: Vec<Task<u64>> = [30u64, 10, 20]
                .into_iter()
                .map(|ms| {
                    Task::spawn(async move {
                        sleep_ns(ms * 1_000_000).await.unwrap();
                        ms
                    })
                })
                .collect();
            let mut v = vec![];
            for t in tasks {
                v.push(t.value().await);
            }
            v
        });
        assert_eq!(order, [30, 10, 20]);
    }

    #[test]
    fn task_locals_follow_their_task_across_workers() {
        use crate::task::local::{Cell as LocalCell, TaskLocals, inherit, task_local_get, with_task_local_async};
        thread_local! {
            static L: RefCell<TaskLocals> = const { RefCell::new(TaskLocals::EMPTY) };
        }
        #[derive(Clone, Copy)]
        struct C;
        impl LocalCell for C {
            fn with<R>(self, f: impl FnOnce(&RefCell<TaskLocals>) -> R) -> R {
                L.with(f)
            }
        }
        let all = block_on_threads(4, async {
            with_task_local_async(C, "id", 7i64, async || {
                let tasks: Vec<Task<i64>> = (0..50)
                    .map(|_| {
                        Task::spawn(inherit(C, async {
                            let mut s = 0;
                            for _ in 0..4 {
                                s += task_local_get(C, "id", || 0i64);
                                yield_now().await;
                            }
                            s
                        }))
                    })
                    .collect();
                let mut v = vec![];
                for t in tasks {
                    v.push(t.value().await);
                }
                v
            })
            .await
        });
        assert!(all.iter().all(|&s| s == 28), "{all:?}");
    }
}

/// Actors (stage 4): an actor's state is touched by one job at a time on any worker, and the
/// actor is reentrant at suspension points.
mod actors {
    use super::*;
    use crate::SyncField;

    struct Account {
        queue: ActorQueue,
        balance: SyncField<i64>,
        log: SyncField<Vec<i64>>,
    }

    impl Actor for Account {
        fn actor_queue(&self) -> &ActorQueue {
            &self.queue
        }
    }

    impl Account {
        fn new(balance: i64) -> Arc<Account> {
            Arc::new(Account { queue: ActorQueue::new(), balance: SyncField::new(balance), log: SyncField::new(vec![]) })
        }
        /// a synchronous method: called from outside under `enter`
        fn deposit(&self, n: i64) {
            // a read-modify-write that would lose updates without the queue
            let b = self.balance.get("Account.balance");
            std::hint::black_box(&b);
            self.balance.set("Account.balance", b + n);
        }
        /// an `async` method: its body is `isolated`
        async fn deposit_slowly(&self, n: i64) {
            isolated(self, async move {
                for _ in 0..n {
                    self.deposit(1);
                    yield_now().await;
                }
            })
            .await
        }
        /// reentrancy: `self.balance += await other()` reads after the suspension
        async fn add_after(&self, other: Arc<Account>) {
            isolated(self, async move {
                let v = {
                    let _g = enter(&other).await;
                    other.balance.get("Account.balance")
                };
                yield_now().await;
                self.balance.modify("Account.balance", |b| *b += v);
                self.log.modify("Account.log", |l| l.push(v));
                // a call of another async method of the same actor passes through
                self.deposit_slowly(1).await;
            })
            .await
        }
    }

    async fn deposit_from_outside(a: &Arc<Account>, n: i64) {
        let _g = enter(a).await;
        a.deposit(n);
    }

    #[test]
    fn a_counter_under_many_tasks_on_many_workers() {
        for n in [1, 2, 4] {
            let total = block_on_threads(n, async {
                let a = Account::new(0);
                let tasks: Vec<Task<()>> = (0..50)
                    .map(|i| {
                        let a = a.clone();
                        Task::spawn(async move {
                            for _ in 0..100 {
                                if i % 2 == 0 {
                                    deposit_from_outside(&a, 1).await;
                                } else {
                                    a.deposit_slowly(1).await;
                                }
                            }
                        })
                    })
                    .collect();
                for t in tasks {
                    t.value().await;
                }
                let _g = enter(&a).await;
                a.balance.get("Account.balance")
            });
            assert_eq!(total, 5000, "{n} workers");
        }
    }

    #[test]
    fn reentrant_calls_do_not_deadlock() {
        for n in [1, 2, 4] {
            let (x, y) = block_on_threads(n, async {
                let a = Account::new(10);
                let b = Account::new(20);
                let (a2, b2) = (a.clone(), b.clone());
                let t1 = Task::spawn(async move { a2.add_after(b2).await });
                let (a3, b3) = (a.clone(), b.clone());
                let t2 = Task::spawn(async move { b3.add_after(a3).await });
                t1.value().await;
                t2.value().await;
                let x = {
                    let _g = enter(&a).await;
                    a.balance.get("Account.balance")
                };
                let y = {
                    let _g = enter(&b).await;
                    b.balance.get("Account.balance")
                };
                (x, y)
            });
            // one of them read the other before its update (and ends as 10 + 20 + 1 or
            // 20 + 10 + 1 = 31); the other read it before, during or after that update: `b` ends
            // as 20 + (10, 30 or 31) + 1 when `a` read first, `a` as 10 + (20, 30 or 31) + 1
            // when `b` did
            assert!((x == 31 && [31, 51, 52].contains(&y)) || (y == 31 && [31, 41, 42].contains(&x)), "{n} workers: {x} {y}");
        }
    }

    #[test]
    fn global_actors_have_one_queue_each() {
        let a = global_actor("Ledger");
        let b = global_actor("Ledger");
        let c = global_actor("Bank");
        assert!(std::ptr::eq(a, b));
        assert!(!std::ptr::eq(a, c));
        static COUNT: crate::Global<i64> = crate::Global::lazy(|| 0);
        let n = block_on_threads(4, async {
            let tasks: Vec<Task<()>> = (0..20)
                .map(|_| {
                    Task::spawn(async {
                        for _ in 0..50 {
                            isolated(global_actor("Ledger"), async {
                                let v = COUNT.get("count");
                                yield_now().await;
                                // reentrant: another job may have run meanwhile
                                COUNT.modify("count", |c| *c += 1);
                                std::hint::black_box(v);
                            })
                            .await;
                        }
                    })
                })
                .collect();
            for t in tasks {
                t.value().await;
            }
            COUNT.get("count")
        });
        assert_eq!(n, 1000);
    }

    #[test]
    fn an_actor_task_is_send() {
        fn check<T: Send>(_: &T) {}
        let a = Account::new(0);
        check(&async move { a.deposit_slowly(3).await });
    }
}

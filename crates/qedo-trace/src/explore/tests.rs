use super::*;
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

type Checked = Result<Verdict, String>;

fn fails(names: &[&str]) -> impl Fn(&str) -> Checked {
    let failed: Vec<_> = names.iter().map(|n| n.to_string()).collect();
    move |_| {
        Ok(Verdict {
            text: "report\n".into(),
            failed: failed.clone(),
        })
    }
}

fn fine(_: &str) -> Checked {
    fails(&[])("")
}

/// The state of code whose values do not matter.
fn some<T>(_: &T) -> Value {
    json!({"x": 1})
}

fn system(tracer: Tracer) -> System<Tracer> {
    System::new(tracer, some)
}

fn idle<T>(_: &T) -> bool {
    false
}

/// Logs so many steps, reaches a checkpoint and says that it took `says`.
fn logs(n: usize, says: usize) -> impl Fn(&Tracer) -> usize {
    move |tracer| {
        for _ in 0..n {
            tracer.step("s").emit();
        }
        tracer.checkpoint(0);
        says
    }
}

fn two(n: usize, says: usize) -> impl Fn(Tracer) -> System<Tracer> {
    move |tracer| {
        system(tracer)
            .call("a", logs(n, says))
            .call("a", logs(n, says))
    }
}

/// A system whose first call is the interesting one.
fn first<S: Steps>(
    run: impl Fn(&Tracer) -> S + Send + Clone + 'static,
) -> impl Fn(Tracer) -> System<Tracer> {
    move |tracer| system(tracer).call("", run.clone()).call("", idle)
}

fn only(order: &str) -> Options {
    Options {
        only: Some(order.into()),
        ..Options::default()
    }
}

fn sample(n: usize) -> Options {
    Options {
        sample: Some(n),
        ..Options::default()
    }
}

fn max(max: usize) -> Options {
    Options {
        max,
        ..Options::default()
    }
}

fn timeout(ms: u64) -> Options {
    Options {
        timeout: Duration::from_millis(ms),
        ..Options::default()
    }
}

#[track_caller]
fn refuses<T: Send + Sync + 'static>(
    new_system: impl FnMut(Tracer) -> System<T>,
    options: &Options,
    start: &str,
) -> String {
    let why = check(new_system, options, fine).unwrap_err();
    assert!(why.starts_with(start), "{why}");
    why
}

/// A test that cannot tell anything fails.
#[test]
fn needs_something_to_check() {
    let default = Options::default();
    let ok = two(1, 1);
    refuses(&ok, &max(0), "`max` and `sample` must be at least 1");
    refuses(&ok, &sample(0), "`max` and `sample` must be at least 1");
    let both = Options {
        sample: Some(1),
        ..only("1,1,2,2")
    };
    refuses(&ok, &both, "set only one of `only` and `sample`");
    refuses(&ok, &only("1,x"), "\"1,x\" is not an order of calls");
    refuses(&ok, &only("0,1"), "\"0,1\" is not an order of calls");
    let cannot = "the calls cannot run in the order 1,1,";
    refuses(&ok, &only("1,1,1,2,2"), cannot);
    refuses(&ok, &only("1,1,2"), cannot);
    let ended = "the calls ended before the order 1,1,2,2,1 did";
    refuses(&ok, &only("1,1,2,2,1"), ended);
    let more = "there are more than 5 orders; the first 5 follow the model";
    refuses(&ok, &max(5), more);

    let step = "in the order 1,1, call 1 (a) returned that it took ";
    refuses(
        two(0, 1),
        &default,
        &format!("{step}1 step, but it logged 0"),
    );
    refuses(
        two(3, 2),
        &default,
        &format!("{step}2 steps, but it logged 3"),
    );
    refuses(
        two(1, 0),
        &default,
        &format!("{step}0 steps, but it logged 1"),
    );
    refuses(
        two(0, 0),
        &default,
        "the code refused every call in every order",
    );
    refuses(
        first(|t| t.step("s").emit()),
        &default,
        "no call reached a checkpoint",
    );

    refuses(system, &default, "the system needs two calls or more");
    let one = |t| system(t).call("", logs(1, 1));
    refuses(one, &default, "the system needs two calls or more");
    let early = |t: Tracer| {
        t.init().emit();
        two(1, 1)(t)
    };
    refuses(
        early,
        &default,
        "the system logged an event before its first call",
    );
    let loops = first(|t| (0..=MAX_CHECKPOINTS).for_each(|_| t.checkpoint(1)));
    refuses(
        loops,
        &default,
        "call 1 reached more than 100 checkpoints. If it waits for another call in a loop",
    );
    let enough = first(|t| {
        (0..MAX_CHECKPOINTS).for_each(|_| t.checkpoint(1));
        t.step("s").emit();
    });
    check(enough, &default, fine).unwrap();

    let no_command = |_: &str| Err("no command".into());
    assert_eq!(check(&ok, &default, no_command).unwrap_err(), "no command");
    assert!(check(&ok, &default, fails(&["7"])).is_err());
}

#[test]
fn tells_how_a_call_ends() {
    let panics = |t| {
        system(t)
            .call("", logs(1, 1))
            .call::<()>("b", |_| panic!("ouch"))
    };
    let why = refuses(
        panics,
        &Options::default(),
        "in the order 1,1,2, call 2 (b) panicked: ouch",
    );
    assert!(why.ends_with("ouch"));
    let formatted = first(|_| {
        if true {
            panic!("ouch {}", 1)
        }
    });
    refuses(
        formatted,
        &Options::default(),
        "in the order 1, call 1 panicked: ouch 1",
    );
    let other = first(|_| {
        if true {
            std::panic::panic_any(1)
        }
    });
    refuses(
        other,
        &Options::default(),
        "in the order 1, call 1 panicked: with a value that is no text",
    );
}

#[test]
fn needs_the_values() {
    let with = |last: Value| {
        move |tracer: Tracer| {
            let (reads, last) = (AtomicUsize::new(0), last.clone());
            System::new(tracer, move |_| {
                match reads.fetch_add(1, Ordering::SeqCst) {
                    0 => json!({"x": 1}),
                    _ => last.clone(),
                }
            })
            .call("", logs(1, 1))
            .call("", idle)
        }
    };
    let default = Options::default();
    check(with(json!({"x": 1})), &default, fine).unwrap();
    refuses(with(json!({})), &default, "in the order 1,1,2, the state has no variables. Without the values, a lost update would look right");
    refuses(
        with(json!([1])),
        &default,
        "in the order 1,1,2, the state must be an object with the variables by name, not [1]",
    );
    let keys = |t| {
        let map = std::collections::BTreeMap::from([((1, 2), 3)]);
        System::new(t, move |_| map.clone())
            .call("", idle)
            .call("", idle)
    };
    refuses(
        keys,
        &default,
        "the state cannot be written as JSON: key must be a string",
    );
    let never = |t| System::new(t, |_| json!({})).call("", idle).call("", idle);
    refuses(never, &default, "the state has no variables");
    let late = |t| {
        let reads = AtomicUsize::new(0);
        System::new(t, move |t: &Tracer| {
            if reads.fetch_add(1, Ordering::SeqCst) == 1 {
                t.step("late").emit();
            }
            some(t)
        })
        .call("", idle)
        .call("", idle)
    };
    refuses(
        late,
        &default,
        "in the order 1,2, an event was logged after the calls had returned",
    );
}

/// Counts the copies that live.
struct Live(&'static AtomicUsize);

impl Live {
    fn new(count: &'static AtomicUsize) -> Self {
        assert_eq!(
            count.fetch_add(1, Ordering::SeqCst),
            0,
            "the last system still lives"
        );
        Live(count)
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Code may hold a port or a folder that the next system needs.
#[test]
fn drops_a_system_before_the_next() {
    static CODE: AtomicUsize = AtomicUsize::new(0);
    static STATE: AtomicUsize = AtomicUsize::new(0);
    static CALL: AtomicUsize = AtomicUsize::new(0);
    let new = |t| {
        let (state, call) = (Live::new(&STATE), Live::new(&CALL));
        System::new((t, Live::new(&CODE)), move |_: &(Tracer, Live)| {
            let _ = &state;
            json!({"x": 1})
        })
        .call("", |c| logs(1, 1)(&c.0))
        .call("", move |c| {
            let _ = &call;
            logs(1, 1)(&c.0)
        })
    };
    check(new, &sample(2000), fine).unwrap();
}

/// A `drop` that fails after a failure does not hide it.
#[test]
fn tells_the_failure_not_that_of_a_drop() {
    struct Fussy(Mutex<()>);
    impl Drop for Fussy {
        fn drop(&mut self) {
            drop(self.0.lock().unwrap());
        }
    }
    let new = |_| {
        System::new(Fussy(Mutex::new(())), some)
            .call("", idle)
            .call::<()>("", |f| {
                let _held = f.0.lock();
                panic!("ouch")
            })
    };
    refuses(
        new,
        &Options::default(),
        "in the order 1,2, call 2 panicked: ouch",
    );
}

/// A race may be why the code cannot be dropped, so it is told first.
#[test]
fn drops_the_system_with_care() {
    struct Ends(fn());
    impl Drop for Ends {
        fn drop(&mut self) {
            self.0();
        }
    }
    let with = |end: fn()| {
        move |t: Tracer| {
            let ends = Ends(end);
            let call = |t: &Tracer| logs(1, 1)(t);
            System::new(t, move |t| {
                let _ = &ends;
                some(t)
            })
            .call("", call)
            .call("", call)
        }
    };
    let panics = "in the order 1,1,2,2, dropping the system panicked: ouch";
    let hangs = "in the order 1,1,2,2, the system was not dropped within 50ms";
    for (end, why) in [((|| panic!("ouch")) as fn(), panics), (|| stay(), hangs)] {
        let new = with(end);
        assert_eq!(refuses(new, &timeout(50), why), why);
        let found = check(new, &timeout(50), fails(&["1,1,2,2"])).unwrap_err();
        assert!(found.starts_with("1 of 1 orders fail.\n"), "{found}");
        assert!(
            found.ends_with(&format!("\nNo other orders were tried: {why}")),
            "{found}"
        );
        for options in [only("1,1,2,2"), sample(1)] {
            let options = Options {
                timeout: Duration::from_millis(50),
                ..options
            };
            let found = check(new, &options, fine).unwrap_err();
            assert!(found.contains(&why[21..]), "{found}");
        }
    }
}

/// The state may use code that has checkpoints.
#[test]
fn reads_the_state_through_a_checkpoint() {
    let state = |t: &Tracer| {
        t.checkpoint(1);
        some(t)
    };
    let new = |t| {
        System::new(t, state)
            .call("", logs(1, 1))
            .call("", logs(1, 1))
    };
    check(new, &Options::default(), fine).unwrap();
}

/// Code with a lock that is held where it should not be.
struct Locked(Mutex<()>, Tracer);

#[test]
fn sees_a_lock_around_a_checkpoint() {
    let call = |code: &Locked| {
        let _held = code.0.lock();
        code.1.checkpoint(1);
        code.1.step("s").emit();
    };
    let system = |t| {
        System::new(Locked(Mutex::new(()), t), some)
            .call("", call)
            .call("", call)
    };
    let start = Instant::now();
    let options = Options {
        timeout: Duration::from_millis(50),
        ..only("1,2,1,2")
    };
    refuses(system, &options, "in the order 1,2, call 2 did not go on within 50ms. It may wait for a lock that another call holds at a checkpoint");
    let took = start.elapsed();
    assert!(
        took >= Duration::from_millis(50) && took < Duration::from_secs(5),
        "{took:?}"
    );
}

/// A call that returns with the lock held leaves the state waiting.
#[test]
fn sees_a_state_that_cannot_be_read() {
    let with = |after: fn(&Locked)| {
        move |tracer| {
            let reads = AtomicUsize::new(0);
            System::new(Locked(Mutex::new(()), tracer), move |code: &Locked| {
                if reads.fetch_add(1, Ordering::SeqCst) > 0 {
                    after(code);
                }
                some(code)
            })
            .call("", idle)
            .call("", |code| {
                std::mem::forget(code.0.lock());
                false
            })
        }
    };
    let blocks = with(|code| drop(code.0.lock()));
    refuses(blocks, &timeout(50), "in the order 1,2, the state could not be read within 50ms. It may wait for a lock that a call never released");
    let panics = with(|_| panic!("ouch"));
    refuses(
        panics,
        &timeout(5000),
        "in the order 1,2, reading the state panicked: ouch",
    );
}

/// When an order is given up, the calls that wait at a checkpoint do nothing
/// more: neither go on nor unwind.
#[test]
fn leaves_stopped_calls_alone() {
    struct Tells(mpsc::Sender<()>);
    impl Drop for Tells {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let (went_on, ended) = mpsc::channel();
    let system = move |t| {
        let tells = Tells(went_on.clone());
        system(t)
            .call("", move |t| {
                let _tells = tells;
                t.checkpoint(1);
                false
            })
            .call::<()>("", |_| panic!("ouch"))
    };
    refuses(
        system,
        &only("1,2"),
        "in the order 1,2, call 2 panicked: ouch",
    );
    let wait = Duration::from_millis(50);
    // The sender of the closure is gone, that of the call must not be.
    assert_eq!(
        ended.recv_timeout(wait),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
}

/// Threads that the code starts itself cannot be put in order. They are
/// refused, wherever they reach a checkpoint, and nothing hangs.
#[test]
fn refuses_other_threads() {
    let refused = |new: &dyn Fn(System<Arc<Tracer>>) -> System<Arc<Tracer>>, order: &str| {
        let system = |t| new(System::new(Arc::new(t), some));
        let why = refuses(system, &timeout(30_000), &format!("in the order {order}"));
        let alone = "is not alone: a thread that the code started reached a checkpoint";
        assert!(why.contains(alone), "{why}");
    };
    let reach = |t: &Arc<Tracer>| {
        let t = t.clone();
        thread::spawn(move || t.checkpoint(1))
    };
    let slow = Duration::from_secs(1);
    refused(
        &|s| {
            s.call("", move |t| {
                let both = [reach(t), reach(t)];
                both.into_iter().for_each(|b| drop(b.join()));
            })
            .call("", idle)
        },
        "1, call 1",
    );
    refused(
        &|s| {
            s.call("", move |t| {
                reach(t);
                t.checkpoint(1);
                thread::sleep(slow);
            })
            .call("", idle)
        },
        "1", // It is seen now or in the next part.
    );
    refused(
        &|s| {
            let (open, opened) = mpsc::channel::<()>();
            s.call("", move |t| {
                let t = t.clone();
                thread::spawn(move || {
                    let _ = opened.recv();
                    t.checkpoint(1);
                });
                false
            })
            .call("", move |_| {
                drop(open);
                thread::sleep(slow);
            })
        },
        "1,2, call 2",
    );
}

/// A thread that outlives the last call is seen while the state is read.
#[test]
fn refuses_a_thread_left_behind() {
    let system = |t| {
        let (open, opened) = mpsc::channel::<()>();
        let (tell, reached) = mpsc::channel::<()>();
        let (open, reached) = (Mutex::new(Some(open)), Mutex::new(reached));
        let reads = AtomicUsize::new(0);
        System::new(Arc::new(t), move |t: &Arc<Tracer>| {
            t.checkpoint(1); // Does nothing outside a call.
            if reads.fetch_add(1, Ordering::SeqCst) > 0 {
                open.lock().unwrap().take();
                let _ = reached.lock().unwrap().recv();
            }
            some(t)
        })
        .call("", idle)
        .call("", move |t| {
            let t = t.clone();
            thread::spawn(move || {
                let _ = opened.recv();
                t.checkpoint(1);
                drop(tell);
            });
            false
        })
    };
    refuses(system, &Options::default(), "in the order 1,2, a thread that the code started reached a checkpoint after the calls had returned");
}

/// Code whose second call changes what the first one does.
struct Flag(Mutex<bool>, Tracer);

impl Flag {
    fn new(tracer: Tracer) -> System<Flag> {
        System::new(Flag(Mutex::new(false), tracer), some)
    }
    fn get(&self) -> bool {
        *self.0.lock().unwrap()
    }
    fn set(&self) {
        *self.0.lock().unwrap() = true;
    }
}

/// What the orders before found is told, also when a later one stops.
#[test]
fn tells_what_it_found_before() {
    let system = |t| {
        Flag::new(t)
            .call("", |f| {
                f.1.checkpoint(1);
                assert!(!f.get(), "ouch");
                f.1.step("s").emit();
            })
            .call("", |f| {
                f.set();
                f.1.step("s").emit();
            })
    };
    let default = Options::default();
    assert_eq!(
        check(system, &default, fails(&["1,1,2"])).unwrap_err(),
        "1 of 1 orders fail.\nIn the order 1,1,2, where each number is a call that runs up to its next checkpoint or its end:\nreport\nTo run only this order, set `only: Some(\"1,1,2\".into())`.\nNo other orders were tried: in the order 1,2,1, call 1 panicked: ouch"
    );
    let why = refuses(
        system,
        &default,
        "in the order 1,2,1, call 1 panicked: ouch",
    );
    assert!(why.ends_with("ouch"));
}

/// The orders of calls that take different ways, one of them only after
/// another call.
#[test]
fn tries_every_order() {
    let logs = Mutex::new(String::new());
    let system = |t| {
        Flag::new(t)
            .call("", |f| {
                f.1.checkpoint(7);
                f.set();
                f.1.step("open").emit();
                f.1.step("prop").emit();
                2
            })
            .call("", |f| {
                if !f.get() {
                    return Err("closed");
                }
                f.1.checkpoint(7);
                f.1.step("enter").emit();
                Ok(())
            })
    };
    let summary = check(system, &Options::default(), |log| {
        *logs.lock().unwrap() = log.into();
        fine(log)
    });
    assert_eq!(summary.unwrap(), "orders of 2 calls that follow the model: 3; the code refused 2 of 6 calls, and whether the model allows them was not checked");
    let logs = logs.into_inner().unwrap();
    let mut orders: Vec<String> = Vec::new();
    for line in logs.lines() {
        let event: Value = serde_json::from_str(line).unwrap();
        orders.push(event["qedo"]["run"].as_str().unwrap().into());
    }
    orders.dedup();
    assert_eq!(orders, ["1,1,2,2", "1,2,1", "2,1,1"]);
    let start = r#"{"qedo":{"init":true,"run":"1,1,2,2","seq":0,"state":{"x":1}}}
{"qedo":{"run":"1,1,2,2","seq":1,"step":"open"}}
{"qedo":{"run":"1,1,2,2","seq":2,"step":"prop"}}
{"qedo":{"run":"1,1,2,2","seq":3,"step":"enter"}}
{"qedo":{"end":true,"run":"1,1,2,2","seq":4,"state":{"x":1}}}
{"qedo":{"init":true,"run":"1,2,1","seq":0,"state":{"x":1}}}
"#;
    assert!(logs.starts_with(start), "{logs}");
}

#[test]
fn counts_what_it_runs() {
    let mut systems = 0;
    // The last order, 2,1, has no checkpoint. The others do.
    let system = |t| {
        Flag::new(t)
            .call("a", |f| {
                if !f.get() {
                    f.1.checkpoint(1);
                }
                f.1.step("a").emit();
            })
            .call("", |f| {
                f.set();
                f.1.step("b").emit();
            })
    };
    let mut counted = |t| {
        systems += 1;
        system(t)
    };
    let default = Options::default();
    let all = "orders of 2 calls that follow the model: 3";
    assert_eq!(check(&mut counted, &default, fine).unwrap(), all);
    let drawn = check(&mut counted, &sample(50), fine).unwrap();
    assert_eq!(
        drawn,
        format!("{all}, from 50 random draws, not all that are possible")
    );
    assert_eq!(systems, 53);
    assert_eq!(
        check(system, &only("1, 2, 1"), fine).unwrap(),
        "orders of 2 calls that follow the model: 1, because `only` is set. The others were not tried"
    );
    assert_eq!(check(system, &max(3), fine).unwrap(), all);
    let refused = |t| {
        Flag::new(t)
            .call("a", |f| {
                f.1.checkpoint(1);
                f.1.step("a").emit()
            })
            .call("b", idle)
    };
    assert_eq!(
        check(refused, &default, fine).unwrap(),
        format!("{all}; the code refused call 2 (b) in every order; the code refused 3 of 6 calls, and whether the model allows them was not checked")
    );
    // The simplest order is told first, then up to ten others.
    let mut failed = vec!["1,2,1", "1,1,2", "2,1"];
    let why = check(system, &default, fails(&failed)).unwrap_err();
    assert!(
        why.starts_with("3 of 3 orders fail.\nIn the order 1,1,2, where"),
        "{why}"
    );
    assert!(why.contains("its end:\n  1 is a\nreport\nTo run"), "{why}");
    assert!(why.ends_with("Other orders that fail: 1,2,1  2,1"), "{why}");
    failed.extend(["3"; 8]);
    let why = check(system, &default, fails(&failed)).unwrap_err();
    assert!(why.ends_with("  3"), "{why}");
    failed.push("3");
    let why = check(system, &default, fails(&failed)).unwrap_err();
    assert!(why.ends_with("  3  and 1 more"), "{why}");
}

#[test]
fn draws_every_order_and_other_ones_with_another_seed() {
    let drawn = |seed| {
        let orders = Mutex::new(Vec::new());
        let options = Options { seed, ..sample(3) };
        check(two(1, 1), &options, |log| {
            let starts = log.lines().filter(|l| l.contains("init"));
            orders.lock().unwrap().extend(starts.map(String::from));
            fine(log)
        })
        .unwrap();
        orders.into_inner().unwrap()
    };
    assert_eq!(drawn(1), drawn(1));
    assert!((2..9).any(|seed| drawn(seed) != drawn(1)));
    // The first numbers of the published SplitMix64 for the seed 0.
    let mut state = 0;
    assert_eq!(random(&mut state), 0xe220_a839_7b1d_cdaf);
    assert_eq!(random(&mut state), 0x6e78_9e6a_a1b9_65f4);
}

#[test]
fn needs_code_that_repeats() {
    let mut round = 0;
    let changes = move |t| {
        round += 1;
        let one = if round > 1 { 0 } else { 1 };
        let quick = move |t: &Tracer| {
            if one == 1 {
                return logs(1, 1)(t);
            }
            0
        };
        system(t).call("", quick).call("", logs(1, 1))
    };
    refuses(changes, &Options::default(), "the same order of calls did not end or stop at the same places twice. The code must do the same each time");

    let with = |values: fn(usize) -> Value| {
        let mut round = 0;
        move |t| {
            round += 1;
            let values = values(round % 2);
            let call = move |t: &Tracer| {
                t.checkpoint(1);
                t.step("s").state("m", &values).emit();
            };
            system(t).call("", call.clone()).call("", call)
        }
    };
    let why = check(with(|n| json!(n)), &sample(50), fine).unwrap_err();
    assert!(
        why.contains(" gave other events the second time. The code must do the same each time"),
        "{why}"
    );
    // A set may be written in any order.
    let sets = with(|n| [json!([[1, 2], [3]]), json!([[3], [2, 1]])][n].clone());
    check(sets, &sample(50), fine).unwrap();
}

#[test]
fn counts_steps() {
    assert_eq!(
        (true.steps(), false.steps(), ().steps(), 3.steps()),
        (1, 0, 1, 3)
    );
    assert_eq!(Ok::<_, ()>(2).steps(), 2);
    assert_eq!(Err::<(), _>("no").steps(), 0);
}

/// An answer that is not one is never a pass.
#[cfg(unix)]
#[test]
fn doubts_the_command() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qedo-trace-commands-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |name: &str, script: &str| {
        let command = dir.join(name);
        std::fs::write(&command, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&command, PermissionsExt::from_mode(0o700)).unwrap();
        // Another test that starts a process may hold the file open for a moment.
        loop {
            match verify_runs(command.as_os_str(), "m.qed", Some("M"), "a log") {
                Err(why) if why.contains("os error 26") => thread::yield_now(),
                Err(why) => return Err(why),
                Ok(verdict) => return Ok((verdict.text, verdict.failed.join(" "))),
            }
        }
    };
    let wrong = "echo '  ✗ run \"1,2\" does not conform'; ";
    let unknown = "echo '  ? run \"2\" could not be checked'; ";
    let failed = |script: &str| run("failed", script).unwrap().1;
    assert_eq!(failed("exit 0"), "");
    assert_eq!(failed("echo '  ✓ run \"1\"'"), "");
    assert_eq!(failed(&format!("{wrong}exit 1")), "1,2");
    assert_eq!(failed(&format!("{unknown}exit 1")), "2");
    assert_eq!(failed(&format!("{unknown}{wrong}exit 1")), "1,2");
    let doubt = |script: &str, status: &str| {
        let why = run("doubt", script).unwrap_err();
        let start = format!(
            "{} verify could not check the runs ({status}",
            dir.join("doubt").display()
        );
        assert!(why.starts_with(&start), "{why}");
        why
    };
    doubt(&format!("{wrong}exit 0"), "exit status: 0): ");
    doubt(&format!("{wrong}exit 3"), "exit status: 3): ");
    doubt(&format!("{wrong}kill -9 $$"), "signal: 9");
    let why = doubt("echo $6 >&2; exit 1", "exit status: 1): ");
    assert!(why.ends_with("): M\n"), "{why}");
    // The command reads the log, and its file is gone afterwards.
    let (text, _) = run(
        "reads",
        "echo $1 $2 $3 $5 $6; cat \"$4\"; echo; echo \"$4\"",
    )
    .unwrap();
    assert_eq!(text, "verify --complete m.qed --model M\na log\nthe log\n");
    let (path, _) = run("path", "echo \"$4\" | sed s/log$/txt/").unwrap();
    let path = std::path::PathBuf::from(path.trim()).with_extension("log");
    assert!(
        path.starts_with(std::env::temp_dir()) && !path.exists(),
        "{path:?}"
    );
    let none = verify_runs(OsStr::new("/no/such/qedo"), "m.qed", None, "");
    let why = none.err().unwrap();
    assert!(
        why.starts_with("the qedo command is needed to check the runs"),
        "{why}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

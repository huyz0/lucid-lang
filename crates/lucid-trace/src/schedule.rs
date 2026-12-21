//! Cooperative execution of one token from `lucid schedules`.
use crate::{Memory, Tracer};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

struct Schedule {
    ids: Vec<usize>,
    remaining: Vec<usize>,
}

fn parse_schedule(token: &str) -> Result<Schedule, String> {
    let ids = token
        .split(',')
        .map(str::parse::<usize>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "invalid actor ID")?;
    if !token
        .split(',')
        .zip(&ids)
        .all(|(part, id)| part == id.to_string())
    {
        return Err("invalid actor ID".into());
    }
    let n = *ids.iter().max().unwrap();
    if ids.contains(&0) || n > ids.len() || ids.len() > 256 {
        return Err("invalid schedule".into());
    }
    let mut left = vec![0usize; n];
    for &id in &ids {
        left[id - 1] += 1;
    }
    if left.contains(&0) {
        return Err("missing actor".into());
    }
    Ok(Schedule {
        ids,
        remaining: left,
    })
}

/// Build one instance per replay. Run one call per actor and return the commit log.
/// Each token entry grants one segment ending in a checkpoint or completion.
pub fn replay<F>(token: &str, make: impl FnOnce(Tracer) -> F) -> Result<String, String>
where
    F: Fn(u32) -> bool + Send + Sync + 'static,
{
    let Schedule {
        ids,
        remaining: mut left,
    } = parse_schedule(token)?;
    let n = left.len();
    let (gates, receivers): (Vec<_>, Vec<_>) = (0..n)
        .map(|_| {
            let (tx, rx) = mpsc::channel::<()>();
            (tx, Mutex::new(rx))
        })
        .unzip();
    let receivers = Arc::new(receivers);
    let (signal, events) = mpsc::channel();
    let log = Arc::new(Memory::default());
    let mut tracer = Tracer::new(log.clone()).with_run(token);
    let (pause, wait) = (signal.clone(), receivers.clone());
    tracer.checkpoint = Some(Box::new(move |id| {
        let _ = pause.send(Ok((id as usize, false)));
        // Closing all gates on divergence releases any parked workers.
        let granted = wait[id as usize - 1].lock().unwrap().recv();
        if granted.is_err() {
            std::panic::resume_unwind(Box::new("schedule stopped"));
        }
    }));
    let action = Arc::new(make(tracer));
    let mut workers = Vec::new();
    for id in 1..=n {
        let (action, signal, wait) = (action.clone(), signal.clone(), receivers.clone());
        workers.push(std::thread::spawn(move || {
            if wait[id - 1].lock().unwrap().recv().is_err() {
                return;
            }
            let result = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                action(id as u32)
            })) {
                Ok(true) => Ok((id, true)),
                Ok(false) => Err("action refused"),
                Err(_) => Err("action panicked"),
            };
            let _ = signal.send(result);
        }));
    }
    for id in ids {
        gates[id - 1].send(()).map_err(|_| "worker stopped")?;
        left[id - 1] -= 1;
        let event = events
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| format!("schedule {token} timed out at actor {id}"))?
            .map_err(|e| format!("schedule {token}: actor {id}: {e}"))?;
        if event != (id, left[id - 1] == 0) {
            return Err(format!("schedule {token} diverged at actor {id}"));
        }
    }
    // No more grants are possible. Release any worker still parked at a
    // checkpoint before waiting for it to terminate.
    drop(gates);
    for worker in workers {
        worker.join().map_err(|_| "worker panicked")?
    }
    Ok(log.lines())
}

#[cfg(test)]
mod tests {
    use super::replay;
    use std::sync::{Arc, Mutex};

    #[test]
    fn multiple_checkpoints() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        let log = replay("2,1,1,2,1,2", |t| {
            move |id| {
                for _ in 0..2 {
                    record.lock().unwrap().push(id);
                    t.checkpoint(id);
                }
                record.lock().unwrap().push(id);
                t.step("commit").actor("Worker", id).emit();
                true
            }
        })
        .unwrap();
        assert_eq!(*seen.lock().unwrap(), [2, 1, 1, 2, 1, 2]);
        assert_eq!(log.matches("\"run\":\"2,1,1,2,1,2\"").count(), 2);
    }
    #[test]
    fn segment_limit_is_inclusive_and_checked_before_spawning() {
        for token in ["0".into(), "2".into(), vec!["1"; 257].join(",")] {
            assert_eq!(
                replay(&token, |_| |_| true).unwrap_err(),
                "invalid schedule"
            );
        }
        let token = vec!["1"; 256].join(",");
        replay(&token, |t| {
            move |id| {
                for _ in 1..256 {
                    t.checkpoint(id);
                }
                true
            }
        })
        .unwrap();
    }
    #[test]
    fn fails_closed() {
        for bad in ["", "01", "0", "2", "2,2", "actor", "1,1", "1,"] {
            assert!(replay(bad, |_| |_| true).is_err());
        }
        assert!(replay("1", |_| |_| false).unwrap_err().contains("refused"));
        assert!(replay("1", |_| |_| panic!("test"))
            .unwrap_err()
            .contains("panicked"));
        assert!(replay("1", |t| move |id| {
            t.checkpoint(id);
            true
        })
        .unwrap_err()
        .contains("diverged"));
    }
}

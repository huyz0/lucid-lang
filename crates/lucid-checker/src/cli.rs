//! Helpers of the `lucid` command line that are worth testing on their own:
//! durations, progress lines and when to print them, disk options.

use crate::explore::{DiskOptions, Progress};
use crate::report::group;
use std::time::{Duration, Instant};

/// `90`, `90s`, `10m` or `2h`.
pub fn parse_duration(t: &str) -> Option<Duration> {
    let (num, unit) = match t.find(|c: char| !c.is_ascii_digit()) {
        Some(i) => t.split_at(i),
        None => (t, "s"),
    };
    let n: u64 = num.parse().ok()?;
    let secs = match unit {
        "s" => n,
        "m" => n.checked_mul(60)?,
        "h" => n.checked_mul(3600)?,
        _ => return None,
    };
    Some(Duration::from_secs(secs))
}

/// The disk options of `lucid check`: `--disk DIR`, `--resume` and
/// `--checkpoint-every T`, for `files` model files.
pub fn disk_options(
    dir: Option<&str>,
    resume: bool,
    every: Option<&str>,
    files: usize,
) -> Result<Option<DiskOptions>, String> {
    let Some(dir) = dir else {
        if resume || every.is_some() {
            return Err("--resume and --checkpoint-every need --disk DIR".into());
        }
        return Ok(None);
    };
    if !cfg!(unix) {
        return Err("--disk is only available on Unix systems".into());
    }
    if files > 1 {
        return Err("--disk takes one model file at a time".into());
    }
    let every = match every {
        None => Duration::from_secs(600),
        Some(t) => match parse_duration(t) {
            Some(d) if d > Duration::ZERO => d,
            _ => {
                return Err(format!(
                    "--checkpoint-every: expected a duration such as 90s, 10m or 2h, not `{t}`"
                ))
            }
        },
    };
    Ok(Some(DiskOptions {
        dir: dir.into(),
        resume,
        every,
        model: 0,
    }))
}

/// One line of progress.
pub fn progress_line(p: &Progress, elapsed: Duration) -> String {
    let secs = elapsed.as_secs_f64().max(0.001);
    format!(
        "  {:>4.0}s: {} states ({}/s), {} to explore, depth {}, {} steps, {} MB",
        secs,
        group(p.states),
        group((p.states as f64 / secs) as usize),
        group(p.queue),
        p.depth,
        group(p.edges),
        p.memory / (1 << 20)
    )
}

/// Decides when to print progress: not before `delay` has passed since the
/// start, then at most once every `every`.
pub struct Gate {
    start: Instant,
    delay: Duration,
    every: Duration,
    last: Option<Instant>,
}

impl Gate {
    pub fn new(start: Instant, delay: Duration, every: Duration) -> Gate {
        Gate {
            start,
            delay,
            every,
            last: None,
        }
    }

    /// Whether to print at `now` (and if so, counts it as printed).
    pub fn due(&mut self, now: Instant) -> bool {
        let early = now.saturating_duration_since(self.start) < self.delay;
        let recent = self
            .last
            .is_some_and(|l| now.saturating_duration_since(l) < self.every);
        if early || recent {
            return false;
        }
        self.last = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("90"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("90s"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("10m"), Some(Duration::from_secs(600)));
        assert_eq!(parse_duration("2h"), Some(Duration::from_secs(7200)));
        for bad in [
            "",
            "m",
            "5x",
            "1.5h",
            "-3",
            "99999999999999999999h",
            "6148914691236517206h",
        ] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn disk_options_need_a_directory_and_one_file() {
        assert!(disk_options(None, false, None, 3).unwrap().is_none());
        assert!(disk_options(None, true, None, 1).is_err());
        assert!(disk_options(None, false, Some("5m"), 1).is_err());
        let d = disk_options(Some("run"), false, None, 1).unwrap().unwrap();
        assert_eq!(d.dir, std::path::PathBuf::from("run"));
        assert!(!d.resume);
        assert_eq!(d.every, Duration::from_secs(600));
        let d = disk_options(Some("run"), true, Some("90s"), 1)
            .unwrap()
            .unwrap();
        assert!(d.resume);
        assert_eq!(d.every, Duration::from_secs(90));
        assert!(disk_options(Some("run"), false, None, 2).is_err());
        assert!(disk_options(Some("run"), false, Some("0"), 1).is_err());
        assert!(disk_options(Some("run"), false, Some("soon"), 1).is_err());
    }

    #[test]
    fn progress_lines() {
        let p = Progress {
            states: 1_234_567,
            queue: 4_321,
            edges: 9_876_543,
            depth: 17,
            memory: 3 << 20,
        };
        assert_eq!(
            progress_line(&p, Duration::from_secs(10)),
            "    10s: 1,234,567 states (123,456/s), 4,321 to explore, depth 17, 9,876,543 steps, 3 MB"
        );
        assert!(progress_line(&p, Duration::ZERO).contains("1,234,567,000/s"));
    }

    #[test]
    fn progress_waits_then_prints_at_most_every_period() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut g = Gate::new(t0, s(2), s(5));
        assert!(!g.due(t0));
        assert!(!g.due(t0 + Duration::from_millis(1999)));
        assert!(g.due(t0 + s(2)));
        assert!(!g.due(t0 + s(2)));
        assert!(!g.due(t0 + Duration::from_millis(6999)));
        assert!(g.due(t0 + s(7)));
        assert!(g.due(t0 + s(20)));
        // With no delay, the first call prints.
        let mut now = Gate::new(t0, Duration::ZERO, s(5));
        assert!(now.due(t0));
        assert!(!now.due(t0 + s(1)));
    }
}

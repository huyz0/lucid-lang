//! Runs questions with Z3.

use crate::Answer;
use std::io::{Error, Read, Result, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Z3, with one process for each question. A process could answer several,
/// but many versions corrupt their memory on a `(reset)`.
pub struct Z3 {
    pub program: PathBuf,
    /// Milliseconds for each question.
    pub timeout: u32,
}

impl Z3 {
    /// The answer to each script, in their order. Uses every core.
    pub fn ask(&self, scripts: &[String]) -> Result<Vec<Answer>> {
        self.ask_within(scripts, Duration::MAX)
    }

    /// The same, with this much time for all of them together. Those that get
    /// none stay unknown.
    pub fn ask_within(&self, scripts: &[String], time: Duration) -> Result<Vec<Answer>> {
        let begun = Instant::now();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let next = AtomicUsize::new(0);
        let answers = Mutex::new(vec![None; scripts.len()]);
        let work = || -> Result<()> {
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(script) = scripts.get(i) else {
                    return Ok(());
                };
                let left = time.saturating_sub(begun.elapsed());
                let answer = self.solve(script, left)?;
                answers.lock().expect("no thread panics")[i] = Some(answer);
            }
        };
        std::thread::scope(|s| {
            let threads = 0..cores.min(scripts.len());
            let threads: Vec<_> = threads.map(|_| s.spawn(work)).collect();
            threads
                .into_iter()
                .try_for_each(|t| t.join().expect("no thread panics"))
        })?;
        let answers = answers.into_inner().expect("no thread panics");
        Ok(answers.into_iter().flatten().collect())
    }

    fn solve(&self, script: &str, left: Duration) -> Result<Answer> {
        // Z3 takes 0 as no limit.
        let left = u32::try_from(left.as_millis()).unwrap_or(u32::MAX);
        if left == 0 {
            return Ok(Answer::Unknown("there was no time for it".into()));
        }
        let timeout = self.timeout.min(left);
        let mut child = Command::new(&self.program)
            .args(["-in", "-smt2", &format!("-t:{timeout}")])
            // Values in full, without names for parts of them.
            .args(["pp.max_depth=1000000", "pp.min_alias_size=1000000"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::other(format!("z3: {e}")))?;
        let mut input = child.stdin.take().expect("a pipe");
        let mut output = child.stdout.take().expect("a pipe");
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let mut text = vec![];
            let read = output.read_to_end(&mut text);
            send.send(read.map(|_| String::from_utf8_lossy(&text).into_owned()))
        });
        // Z3 reads the whole script before it prints more than a few lines. A
        // process that ends early shows in its output.
        let _ = input.write_all(with_right_values(script).as_bytes());
        drop(input);
        // Some versions ignore the limit on a few questions.
        let limit = (u64::from(self.timeout) * 2).min(left.into()) + 1000;
        let limit = Duration::from_millis(limit);
        let text = receive.recv_timeout(limit);
        // It stopped by itself, or never will.
        let _ = child.kill();
        child.wait()?;
        let text = text.unwrap_or(Ok(String::new()))?;
        let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
        match first.trim() {
            "unsat" => Ok(Answer::Unsat),
            "sat" => Ok(Answer::Sat(rest.trim().into())),
            "unknown" | "timeout" => Ok(Answer::Unknown("the solver found no answer".into())),
            "" => Ok(Answer::Unknown(
                "the solver did not stop, or crashed".into(),
            )),
            _ => Err(Error::other(format!("z3: {}", text.trim()))),
        }
    }
}

/// Z3 4.8.12 reads some arrays of its model wrongly without this option. It
/// comes after the question, because it can also change the search.
fn with_right_values(script: &str) -> String {
    let ask = "(check-sat)\n";
    script.replacen(
        ask,
        &format!("{ask}(set-option :model.inline_def true)\n"),
        1,
    )
}

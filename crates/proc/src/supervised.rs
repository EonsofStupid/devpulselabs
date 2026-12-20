//! Owned helper processes (retired merge 11, from `d063e874`'s intent): every
//! helper a feature starts is owned, stopped when its owner goes, bounded in
//! time, and listed while it runs.
//!
//! - [`spawn`] hands back an [`Owned`] child. Dropping it stops the child, so
//!   no owner can leave a helper behind.
//! - [`run`] runs a one-shot to completion within a deadline.
//! - [`running`] lists what runs now: the internal build's Processes tab
//!   reads it (IB5).
//!
//! Only the direct child is owned. The helpers started this way (ffmpeg,
//! the Lottie renderer, pdftoppm) start no children of their own; killing a
//! whole tree needs a job object or a process group, which this
//! dependency-free crate does not claim.

use std::io;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const POLL: Duration = Duration::from_millis(10);
/// How long a killed child gets to be reaped. A kill ends a process at
/// once on every platform the gate runs; this only bounds the wait.
const REAP: Duration = Duration::from_secs(2);

/// One helper that runs now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    /// What it is, in plain words (`"ffmpeg loop"`, `"lottie render"`).
    pub name: &'static str,
    pub pid: u32,
    pub started: SystemTime,
}

static NEXT_KEY: AtomicU64 = AtomicU64::new(1);
static REGISTRY: Mutex<Vec<(u64, Running)>> = Mutex::new(Vec::new());

/// The registry, even after a panic elsewhere poisoned it: a list of
/// running helpers is never left half-written by a push or a retain.
fn registry() -> MutexGuard<'static, Vec<(u64, Running)>> {
    REGISTRY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every helper running now, oldest first.
pub fn running() -> Vec<Running> {
    registry()
        .iter()
        .map(|(_, running)| running.clone())
        .collect()
}

/// A helper this process owns. Dropping it stops the child.
#[derive(Debug)]
pub struct Owned {
    child: Child,
    key: u64,
    listed: bool,
}

/// Starts `command` quietly (no console window) as an owned helper named
/// `name`.
pub fn spawn(name: &'static str, command: &mut Command) -> io::Result<Owned> {
    let child = crate::quiet(command).spawn()?;
    let key = NEXT_KEY.fetch_add(1, Ordering::Relaxed);
    registry().push((
        key,
        Running {
            name,
            pid: child.id(),
            started: SystemTime::now(),
        },
    ));
    Ok(Owned {
        child,
        key,
        listed: true,
    })
}

/// Runs a one-shot helper to completion within `deadline`. Past it, the
/// child is stopped and the error is `TimedOut`; a nonzero exit is returned
/// as it is, for the caller to read.
pub fn run(
    name: &'static str,
    command: &mut Command,
    deadline: Duration,
) -> io::Result<ExitStatus> {
    let mut owned = spawn(name, command)?;
    match owned.wait_for(deadline)? {
        Some(status) => Ok(status),
        None => {
            owned.stop();
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("{name} did not finish within {} s", deadline.as_secs()),
            ))
        }
    }
}

impl Owned {
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.stdin.take()
    }

    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    /// Whether it has exited, without waiting. An exited child leaves the
    /// registry.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        if status.is_some() {
            self.unlist();
        }
        Ok(status)
    }

    /// Waits up to `deadline` for it to exit by itself; `None` when it is
    /// still running.
    pub fn wait_for(&mut self, deadline: Duration) -> io::Result<Option<ExitStatus>> {
        let started = Instant::now();
        loop {
            if let Some(status) = self.try_wait()? {
                return Ok(Some(status));
            }
            let left = deadline.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(POLL.min(left));
        }
    }

    /// Stops it now: killed if still running, then reaped within a bound.
    pub fn stop(&mut self) {
        if !self.listed {
            return;
        }
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let started = Instant::now();
        while started.elapsed() < REAP {
            if !matches!(self.child.try_wait(), Ok(None)) {
                break;
            }
            std::thread::sleep(POLL);
        }
        self.unlist();
    }

    fn unlist(&mut self) {
        if self.listed {
            self.listed = false;
            let key = self.key;
            registry().retain(|(listed, _)| *listed != key);
        }
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    fn fixture(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "supervised::tests::supervised_fixture",
                "--nocapture",
            ])
            .env("DPL_PROC_SUPERVISED_FIXTURE", mode)
            .stdin(Stdio::null());
        command
    }

    #[test]
    fn supervised_fixture() {
        match std::env::var("DPL_PROC_SUPERVISED_FIXTURE").as_deref() {
            Ok("hang") => std::thread::sleep(Duration::from_secs(30)),
            Ok("exit-3") => std::process::exit(3),
            Ok("stdin-echo") => {
                let mut line = String::new();
                let _ = std::io::stdin().read_line(&mut line);
                println!("got {}", line.trim());
            }
            _ => {}
        }
    }

    fn listed(pid: u32) -> bool {
        running().iter().any(|running| running.pid == pid)
    }

    #[test]
    fn a_dropped_helper_is_stopped_and_leaves_the_registry() {
        let mut owned = spawn("test hang", &mut fixture("hang")).unwrap();
        let pid = owned.id();
        assert!(listed(pid), "a running helper is listed");
        assert_eq!(owned.try_wait().unwrap(), None, "still running");
        let started = Instant::now();
        drop(owned);
        assert!(started.elapsed() < REAP + Duration::from_secs(1));
        assert!(!listed(pid), "a stopped helper is not listed");
    }

    #[test]
    fn a_one_shot_past_its_deadline_is_stopped_and_named() {
        let started = Instant::now();
        let error = run(
            "test hang",
            &mut fixture("hang"),
            Duration::from_millis(300),
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(error.to_string().contains("test hang"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_one_shot_that_finishes_returns_its_exit_and_unlists() {
        let status = run("test exit", &mut fixture("exit-3"), Duration::from_secs(20)).unwrap();
        assert_eq!(status.code(), Some(3));
        assert!(running().iter().all(|running| running.name != "test exit"));
    }

    #[test]
    fn pipes_are_lent_to_the_owner() {
        let mut command = fixture("stdin-echo");
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut owned = spawn("test echo", &mut command).unwrap();
        {
            use std::io::Write as _;
            let mut stdin = owned.take_stdin().expect("piped");
            writeln!(stdin, "hello").unwrap();
        }
        let stdout = owned.take_stdout().expect("piped");
        // Read to the end: stopping early would break the child's pipe.
        let lines: Vec<String> = BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .collect();
        let echoed = lines.iter().find(|line| line.starts_with("got "));
        assert_eq!(echoed.map(String::as_str), Some("got hello"));
        assert!(owned.wait_for(Duration::from_secs(20)).unwrap().is_some());
        assert!(!listed(owned.id()));
    }
}

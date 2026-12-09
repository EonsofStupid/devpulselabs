//! The backend's own thread (plan `backend-postgres` §3.2): the app never
//! waits on it. It connects, checks the connection while it is open, tries
//! again while it is not, and reports its health. Store calls run here.
//!
//! In carried mode (§3.9) it also makes sure DevPULSE's own Postgres runs:
//! set up on first use when the depot has it, started before connecting,
//! started again if it stops, and stopped (after the library's dump) by
//! [`Worker::shutdown`] when this process started it.

use crate::address::{Address, Mode, Secret};
use crate::{carried, Backend, BackendError};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often an open connection is checked.
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// How often a backend that did not answer is tried again.
const RETRY_EVERY: Duration = Duration::from_secs(30);
/// How soon DevPULSE's own Postgres is started again after it stops.
const CARRIED_RETRY: Duration = Duration::from_secs(3);

/// The backend's state, for the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// Nothing to connect to on this computer yet.
    NotSetUp { reason: String },
    /// Connecting now.
    Connecting,
    /// Starting DevPULSE's own Postgres (carried mode).
    Starting,
    /// Open, with its schema up to date.
    Ready { address: String, schema: u32 },
    /// It did not answer, or refused this app.
    Unreachable { reason: String },
}

impl Health {
    /// One or two words for the status bar.
    pub fn label(&self) -> &'static str {
        match self {
            Self::NotSetUp { .. } => "not set up",
            Self::Connecting => "connecting",
            Self::Starting => "starting",
            Self::Ready { .. } => "ready",
            Self::Unreachable { .. } => "not reachable",
        }
    }

    /// The whole story, for the backend card.
    pub fn detail(&self) -> String {
        match self {
            Self::NotSetUp { reason } | Self::Unreachable { reason } => reason.clone(),
            Self::Connecting => "Connecting to the backend…".to_owned(),
            Self::Starting => "Starting DevPULSE's own Postgres…".to_owned(),
            Self::Ready { address, schema } => format!("{address}, schema {schema}"),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

/// A store call to run on the backend's thread. It is handed the open
/// backend, or the reason there is none.
type Job = Box<dyn FnOnce(Result<&mut Backend, String>) + Send>;

enum Request {
    Retry,
    Job(Job),
    /// The app is closing: stop what this process started, then answer.
    Shutdown(Sender<()>),
}

/// The handle the app keeps. Clones share the one thread.
#[derive(Clone)]
pub struct Worker {
    requests: Sender<Request>,
    health: Arc<Mutex<Health>>,
}

impl Worker {
    /// Starts the thread. `dir` is where `backend.json` lives; `None` when
    /// the platform has no state folder. `carried` is the depot's Postgres
    /// and the library's dump, when there is a depot Postgres. `wake` runs
    /// each time the health changes.
    pub fn start(
        dir: Option<PathBuf>,
        carried: Option<carried::Setup>,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, String> {
        let (requests, inbox) = mpsc::channel();
        let health = Arc::new(Mutex::new(Health::Connecting));
        let shared = Arc::clone(&health);
        std::thread::Builder::new()
            .name("dpl-backend".into())
            .spawn(move || {
                let mut state = State {
                    dir,
                    carried,
                    started_here: false,
                    health: shared,
                    wake: Box::new(wake),
                    backend: None,
                };
                state.connect(true);
                loop {
                    let wait = match (&state.backend, &state.carried) {
                        (Some(_), _) => CHECK_EVERY,
                        (None, Some(_)) => CARRIED_RETRY,
                        (None, None) => RETRY_EVERY,
                    };
                    match inbox.recv_timeout(wait) {
                        Ok(Request::Retry) => state.check(true),
                        Ok(Request::Job(job)) => state.run(job),
                        Ok(Request::Shutdown(done)) => {
                            state.shutdown();
                            let _ = done.send(());
                            return;
                        }
                        Err(RecvTimeoutError::Timeout) => state.check(false),
                        Err(RecvTimeoutError::Disconnected) => {
                            state.shutdown();
                            return;
                        }
                    }
                }
            })
            .map_err(|error| format!("the backend's thread did not start: {error}"))?;
        Ok(Self { requests, health })
    }

    /// Runs `job` on the backend's thread and wakes the window when it is
    /// done. Its answer arrives on the returned receiver; without an open
    /// backend the answer is the reason. The caller never waits: it polls
    /// the receiver, and a closed receiver means the thread has stopped.
    pub fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Backend) -> Result<T, String> + Send + 'static,
    ) -> Receiver<Result<T, String>> {
        let (reply, answer) = mpsc::channel();
        let _ = self.requests.send(Request::Job(Box::new(move |backend| {
            let _ = reply.send(backend.and_then(job));
        })));
        answer
    }

    /// The app is closing. A server this process started is dumped to the
    /// library and stopped, unless another DevPULSE window still uses it.
    /// Waits at most `wait`.
    pub fn shutdown(&self, wait: Duration) {
        let (done, finished) = mpsc::channel();
        if self.requests.send(Request::Shutdown(done)).is_ok() {
            let _ = finished.recv_timeout(wait);
        }
    }

    /// Try again now (the card's Retry).
    pub fn retry(&self) {
        let _ = self.requests.send(Request::Retry);
    }

    pub fn health(&self) -> Health {
        self.health
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct State {
    dir: Option<PathBuf>,
    carried: Option<carried::Setup>,
    /// This process started DevPULSE's own Postgres, so it stops it.
    started_here: bool,
    health: Arc<Mutex<Health>>,
    wake: Box<dyn Fn() + Send>,
    backend: Option<Backend>,
}

impl State {
    fn set(&self, health: Health) {
        let mut current = self.health.lock().unwrap_or_else(PoisonError::into_inner);
        if *current != health {
            *current = health;
            drop(current);
            (self.wake)();
        }
    }

    /// Opens the backend. `announce` shows "connecting" first: on the first
    /// try and on Retry, not on the quiet retries in between.
    fn connect(&mut self, announce: bool) {
        if announce {
            self.set(Health::Connecting);
        }
        let Some(dir) = self.dir.as_deref() else {
            self.set(Health::NotSetUp {
                reason: "This computer has no state folder for DevPULSE.".to_owned(),
            });
            return;
        };
        let dir = dir.to_path_buf();
        let opened = self.open(&dir);
        match opened {
            Ok(backend) => {
                self.set(Health::Ready {
                    address: backend.address().to_string(),
                    schema: backend.schema(),
                });
                self.backend = Some(backend);
            }
            Err(error @ crate::BackendError::NotSetUp { .. }) => self.set(Health::NotSetUp {
                reason: error.to_string(),
            }),
            Err(error) => self.set(Health::Unreachable {
                reason: error.to_string(),
            }),
        }
    }

    /// The address, then the backend. With no `backend.json` and a depot
    /// Postgres, carried mode is set up first: nothing for the operator to
    /// do. In carried mode the server is made sure of before connecting.
    fn open(&mut self, dir: &Path) -> Result<Backend, BackendError> {
        let (address, secret) = match (Address::load(dir), &self.carried) {
            (Err(BackendError::NotSetUp { .. }), Some(_)) => {
                let secret = Secret::generate();
                let address = Address::carried(0);
                address.save(dir, &secret)?;
                (address, secret)
            }
            (loaded, _) => loaded?,
        };
        match address.mode {
            Mode::Installed => Backend::open(&address, &secret),
            Mode::Carried => {
                let setup = self
                    .carried
                    .as_ref()
                    .ok_or_else(|| BackendError::NotSetUp {
                        dir: dir.to_path_buf(),
                    })?;
                if !self.started_here {
                    let health = self
                        .health
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    if matches!(health, Health::Connecting) {
                        self.set(Health::Starting);
                    }
                }
                let running = carried::ensure(setup, dir, &secret)?;
                self.started_here |= running.started_here;
                Backend::open(&running.address, &secret)
            }
        }
    }

    /// Closing: a server this process started is dumped to the library and
    /// stopped, unless another DevPULSE window still uses it.
    fn shutdown(&mut self) {
        let (Some(setup), Some(dir), true) =
            (self.carried.clone(), self.dir.clone(), self.started_here)
        else {
            return;
        };
        let Some(mut backend) = self.backend.take() else {
            if let Err(error) = carried::stop(&setup, &dir) {
                eprintln!("dpl-backend: the backend was not stopped: {error}");
            }
            return;
        };
        match backend.others_connected() {
            Ok(0) => {}
            Ok(_) => return,
            Err(error) => eprintln!("dpl-backend: other windows unknown ({error}); stopping"),
        }
        let address = backend.address().clone();
        drop(backend);
        let Ok((_, secret)) = Address::load(&dir) else {
            return;
        };
        if let Err(error) = carried::dump(&setup, &address, &secret) {
            eprintln!("dpl-backend: the library's dump was not written: {error}");
        }
        if let Err(error) = carried::stop(&setup, &dir) {
            eprintln!("dpl-backend: the backend was not stopped: {error}");
        }
    }

    /// Runs one store call, then wakes the window to collect its answer.
    fn run(&mut self, job: Job) {
        match self.backend.as_mut() {
            Some(backend) => job(Ok(backend)),
            None => {
                let health = self
                    .health
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                job(Err(health.detail()));
            }
        }
        (self.wake)();
    }

    /// Checks an open backend, or tries a closed one again.
    fn check(&mut self, asked: bool) {
        match self.backend.as_mut().map(Backend::ping) {
            Some(Ok(())) => {}
            Some(Err(error)) => {
                self.backend = None;
                self.set(Health::Unreachable {
                    reason: error.to_string(),
                });
            }
            None => self.connect(asked),
        }
    }
}

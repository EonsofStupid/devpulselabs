//! The backend's own thread (plan `backend-postgres` §3.2): the app never
//! waits on it. It connects, checks the connection while it is open, tries
//! again while it is not, and reports its health. Later milestones send
//! their store requests here.

use crate::address::Address;
use crate::Backend;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often an open connection is checked.
const CHECK_EVERY: Duration = Duration::from_secs(10);
/// How often a backend that did not answer is tried again.
const RETRY_EVERY: Duration = Duration::from_secs(30);

/// The backend's state, for the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// Nothing to connect to on this computer yet.
    NotSetUp { reason: String },
    /// Connecting now.
    Connecting,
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
            Self::Ready { .. } => "ready",
            Self::Unreachable { .. } => "not reachable",
        }
    }

    /// The whole story, for the backend card.
    pub fn detail(&self) -> String {
        match self {
            Self::NotSetUp { reason } | Self::Unreachable { reason } => reason.clone(),
            Self::Connecting => "Connecting to the backend…".to_owned(),
            Self::Ready { address, schema } => format!("{address}, schema {schema}"),
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

enum Request {
    Retry,
}

/// The handle the app keeps.
pub struct Worker {
    requests: Sender<Request>,
    health: Arc<Mutex<Health>>,
}

impl Worker {
    /// Starts the thread. `dir` is where `backend.json` lives; `None` when
    /// the platform has no state folder. `wake` runs each time the health
    /// changes.
    pub fn start(dir: Option<PathBuf>, wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (requests, inbox) = mpsc::channel();
        let health = Arc::new(Mutex::new(Health::Connecting));
        let shared = Arc::clone(&health);
        std::thread::Builder::new()
            .name("dpl-backend".into())
            .spawn(move || {
                let mut state = State {
                    dir,
                    health: shared,
                    wake: Box::new(wake),
                    backend: None,
                };
                state.connect(true);
                loop {
                    let wait = if state.backend.is_some() {
                        CHECK_EVERY
                    } else {
                        RETRY_EVERY
                    };
                    match inbox.recv_timeout(wait) {
                        Ok(Request::Retry) => state.check(true),
                        Err(RecvTimeoutError::Timeout) => state.check(false),
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .map_err(|error| format!("the backend's thread did not start: {error}"))?;
        Ok(Self { requests, health })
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
        let opened =
            Address::load(dir).and_then(|(address, secret)| Backend::open(&address, &secret));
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

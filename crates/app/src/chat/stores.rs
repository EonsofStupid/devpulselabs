//! The chat host's side of saved bots (plan `backend-postgres` BE2). The
//! window asks; this hands each store call to the backend's worker and gives
//! the answer back to the window on a later frame. Nothing here waits on the
//! backend.

use super::Shared;
use dpl_ai_core::bots::{Bot, BotDraft, BotStore};
use dpl_backend::worker::Worker;
use dpl_workflows::taxonomy::{Boundary, Task, TaxonomyStore};
use std::sync::mpsc::{Receiver, TryRecvError};

/// Said when this window has no backend worker at all.
const NO_BACKEND: &str = "The backend is not running in this window.";

/// The answer to `LoadBots`: every bot and the work taxonomy.
type Loaded = Result<(Vec<Bot>, Vec<Boundary>), String>;

/// One store call in flight.
enum Job {
    Load(Receiver<Loaded>),
    Save(Receiver<Result<Bot, String>>),
    Delete(String, Receiver<Result<(), String>>),
    AddTask(String, Receiver<Result<Task, String>>),
}

/// The backend's worker, once the app attaches it, and the calls in flight.
#[derive(Default)]
pub(super) struct Bots {
    worker: Option<Worker>,
    jobs: Vec<Job>,
}

impl Bots {
    pub(super) fn attach(&mut self, worker: Worker) {
        self.worker = Some(worker);
    }

    /// Whether answers are still due, so the window keeps polling.
    pub(super) fn waiting(&self) -> bool {
        !self.jobs.is_empty()
    }
}

/// Reads every bot and the work taxonomy.
pub(super) fn load(state: &mut Shared) {
    let Some(worker) = state.bots.worker.as_ref() else {
        state.window.bots_unavailable(NO_BACKEND);
        return;
    };
    let answer = worker.run(|backend| {
        let bots = backend.bots().bots()?;
        let taxonomy = backend.taxonomy().boundaries()?;
        Ok((bots, taxonomy))
    });
    state.bots.jobs.push(Job::Load(answer));
}

pub(super) fn save(state: &mut Shared, id: Option<String>, draft: BotDraft) {
    let Some(worker) = state.bots.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let answer = worker.run(move |backend| backend.bots().save(id.as_deref(), &draft));
    state.bots.jobs.push(Job::Save(answer));
}

pub(super) fn delete(state: &mut Shared, id: String) {
    let Some(worker) = state.bots.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let target = id.clone();
    let answer = worker.run(move |backend| backend.bots().delete(&target));
    state.bots.jobs.push(Job::Delete(id, answer));
}

pub(super) fn add_task(state: &mut Shared, boundary: String, name: String) {
    let Some(worker) = state.bots.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let target = boundary.clone();
    let answer = worker.run(move |backend| backend.taxonomy().add_task(&target, &name));
    state.bots.jobs.push(Job::AddTask(boundary, answer));
}

/// A finished answer, if there is one yet. A closed channel means the
/// backend's thread stopped.
fn answer<T>(receiver: &Receiver<Result<T, String>>) -> Option<Result<T, String>> {
    match receiver.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("The backend's thread stopped.".to_owned())),
    }
}

/// Gives the window every answer that has arrived. True when one did.
pub(super) fn poll(state: &mut Shared) -> bool {
    let mut changed = false;
    for job in std::mem::take(&mut state.bots.jobs) {
        let kept = match job {
            Job::Load(receiver) => match answer(&receiver) {
                Some(Ok((bots, taxonomy))) => {
                    state.window.replace_bots(bots, taxonomy);
                    None
                }
                Some(Err(reason)) => {
                    tracing::warn!(%reason, "bots: not read");
                    state.window.bots_unavailable(&reason);
                    None
                }
                None => Some(Job::Load(receiver)),
            },
            Job::Save(receiver) => match answer(&receiver) {
                Some(Ok(bot)) => {
                    tracing::info!(bot = %bot.id, name = %bot.draft.name, "bots: saved");
                    state.window.bot_saved(bot);
                    None
                }
                Some(Err(reason)) => {
                    state.window.bot_failed(&reason);
                    None
                }
                None => Some(Job::Save(receiver)),
            },
            Job::Delete(id, receiver) => match answer(&receiver) {
                Some(Ok(())) => {
                    tracing::info!(bot = %id, "bots: deleted");
                    state.window.bot_deleted(&id);
                    None
                }
                Some(Err(reason)) => {
                    state.window.bot_failed(&reason);
                    None
                }
                None => Some(Job::Delete(id, receiver)),
            },
            Job::AddTask(boundary, receiver) => match answer(&receiver) {
                Some(Ok(task)) => {
                    state.window.task_added(&boundary, task);
                    None
                }
                Some(Err(reason)) => {
                    state.window.bot_failed(&reason);
                    None
                }
                None => Some(Job::AddTask(boundary, receiver)),
            },
        };
        match kept {
            Some(job) => state.bots.jobs.push(job),
            None => changed = true,
        }
    }
    changed
}

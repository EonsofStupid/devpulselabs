//! The chat host's store calls (plan `backend-postgres` BE2): saved bots,
//! provider profiles and the activation ledger. The window and the ledger
//! ask; this hands each call to the backend's worker and gives the answer
//! back on a later frame. Nothing here waits on the backend.

use super::Shared;
use dpl_ai_accounts::{AccountStore, ActivationEvidence, LedgerWrite};
use dpl_ai_core::approval::PermissionMode;
use dpl_ai_core::bots::{Bot, BotDraft, BotStore};
use dpl_ai_profiles::{ProfileStore, ProviderProfile};
use dpl_backend::worker::Worker;
use dpl_workflows::taxonomy::{Boundary, Task, TaxonomyStore};
use std::sync::mpsc::{Receiver, TryRecvError};

/// Said when this window has no backend worker at all.
const NO_BACKEND: &str = "The backend is not running in this window.";

/// Every bot and the work taxonomy.
type Bots = Result<(Vec<Bot>, Vec<Boundary>), String>;
/// The ledger's stored evidence and permission modes.
type Ledger = Result<(Vec<ActivationEvidence>, Vec<(String, PermissionMode)>), String>;

/// One store call in flight.
enum Job {
    LoadBots(Receiver<Bots>),
    SaveBot(Receiver<Result<Bot, String>>),
    DeleteBot(String, Receiver<Result<(), String>>),
    AddTask(String, Receiver<Result<Task, String>>),
    LoadProfiles(Receiver<Result<Vec<ProviderProfile>, String>>),
    SaveProfile(Receiver<Result<ProviderProfile, String>>),
    LoadLedger(Receiver<Ledger>),
    KeepLedger(Receiver<Result<(), String>>),
}

/// The backend's worker, once the app attaches it, and the calls in flight.
#[derive(Default)]
pub(super) struct Stores {
    worker: Option<Worker>,
    jobs: Vec<Job>,
}

impl Stores {
    /// Whether answers are still due, so the window keeps polling.
    pub(super) fn waiting(&self) -> bool {
        !self.jobs.is_empty()
    }
}

/// The app attached the backend's worker: read the profiles and the
/// ledger, and keep what the ledger recorded before it came.
pub(super) fn attach(state: &mut Shared, worker: Worker) {
    state.stores.worker = Some(worker);
    if state.provider_runtime_enabled {
        load_profiles(state);
        load_ledger(state);
        keep_ledger(state);
    }
}

pub(super) fn load_bots(state: &mut Shared) {
    let Some(worker) = state.stores.worker.as_ref() else {
        state.window.bots_unavailable(NO_BACKEND);
        return;
    };
    let answer = worker.run(|backend| {
        let bots = backend.bots().bots()?;
        let taxonomy = backend.taxonomy().boundaries()?;
        Ok((bots, taxonomy))
    });
    state.stores.jobs.push(Job::LoadBots(answer));
}

pub(super) fn save_bot(state: &mut Shared, id: Option<String>, draft: BotDraft) {
    let Some(worker) = state.stores.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let answer = worker.run(move |backend| backend.bots().save(id.as_deref(), &draft));
    state.stores.jobs.push(Job::SaveBot(answer));
}

pub(super) fn delete_bot(state: &mut Shared, id: String) {
    let Some(worker) = state.stores.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let target = id.clone();
    let answer = worker.run(move |backend| backend.bots().delete(&target));
    state.stores.jobs.push(Job::DeleteBot(id, answer));
}

pub(super) fn add_task(state: &mut Shared, boundary: String, name: String) {
    let Some(worker) = state.stores.worker.as_ref() else {
        state.window.bot_failed(NO_BACKEND);
        return;
    };
    let target = boundary.clone();
    let answer = worker.run(move |backend| backend.taxonomy().add_task(&target, &name));
    state.stores.jobs.push(Job::AddTask(boundary, answer));
}

fn load_profiles(state: &mut Shared) {
    if let Some(worker) = state.stores.worker.as_ref() {
        let answer = worker.run(|backend| backend.profiles().profiles());
        state.stores.jobs.push(Job::LoadProfiles(answer));
    }
}

pub(super) fn save_profile(state: &mut Shared, profile: ProviderProfile) {
    let Some(worker) = state.stores.worker.as_ref() else {
        tracing::warn!("provider profile not kept: {NO_BACKEND}");
        return;
    };
    let answer = worker.run(move |backend| {
        backend.profiles().save(&profile)?;
        Ok(profile)
    });
    state.stores.jobs.push(Job::SaveProfile(answer));
}

fn load_ledger(state: &mut Shared) {
    if let Some(worker) = state.stores.worker.as_ref() {
        let answer = worker.run(|backend| {
            let evidence = backend.accounts().evidence()?;
            let modes = backend.accounts().permission_modes()?;
            Ok((evidence, modes))
        });
        state.stores.jobs.push(Job::LoadLedger(answer));
    }
}

/// Hands the ledger's new records to the backend, in order. Before the
/// worker is attached they wait in the ledger.
fn keep_ledger(state: &mut Shared) {
    let Some(worker) = state.stores.worker.as_ref() else {
        return;
    };
    let writes: Vec<LedgerWrite> = state
        .activation_ledger
        .as_mut()
        .map(dpl_ai_accounts::ActivationLedger::take_writes)
        .unwrap_or_default();
    if writes.is_empty() {
        return;
    }
    let answer = worker.run(move |backend| {
        let mut accounts = backend.accounts();
        for write in &writes {
            accounts.write(write)?;
        }
        Ok(())
    });
    state.stores.jobs.push(Job::KeepLedger(answer));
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

/// Keeps the ledger's new records, then gives the window and the ledger
/// every answer that has arrived. True when one did.
pub(super) fn poll(state: &mut Shared) -> bool {
    keep_ledger(state);
    let mut changed = false;
    for job in std::mem::take(&mut state.stores.jobs) {
        match settle(state, job) {
            Some(job) => state.stores.jobs.push(job),
            None => changed = true,
        }
    }
    changed
}

/// One job: its answer applied, or the job handed back while none has come.
fn settle(state: &mut Shared, job: Job) -> Option<Job> {
    match job {
        Job::LoadBots(receiver) => match answer(&receiver) {
            None => return Some(Job::LoadBots(receiver)),
            Some(Ok((bots, taxonomy))) => state.window.replace_bots(bots, taxonomy),
            Some(Err(reason)) => {
                tracing::warn!(%reason, "bots: not read");
                state.window.bots_unavailable(&reason);
            }
        },
        Job::SaveBot(receiver) => match answer(&receiver) {
            None => return Some(Job::SaveBot(receiver)),
            Some(Ok(bot)) => {
                tracing::info!(bot = %bot.id, name = %bot.draft.name, "bots: saved");
                state.window.bot_saved(bot);
            }
            Some(Err(reason)) => state.window.bot_failed(&reason),
        },
        Job::DeleteBot(id, receiver) => match answer(&receiver) {
            None => return Some(Job::DeleteBot(id, receiver)),
            Some(Ok(())) => {
                tracing::info!(bot = %id, "bots: deleted");
                state.window.bot_deleted(&id);
            }
            Some(Err(reason)) => state.window.bot_failed(&reason),
        },
        Job::AddTask(boundary, receiver) => match answer(&receiver) {
            None => return Some(Job::AddTask(boundary, receiver)),
            Some(Ok(task)) => state.window.task_added(&boundary, task),
            Some(Err(reason)) => state.window.bot_failed(&reason),
        },
        Job::LoadProfiles(receiver) => match answer(&receiver) {
            None => return Some(Job::LoadProfiles(receiver)),
            Some(Ok(profiles)) => state.window.replace_provider_profiles(profiles),
            Some(Err(reason)) => tracing::warn!(%reason, "provider profiles: not read"),
        },
        Job::SaveProfile(receiver) => match answer(&receiver) {
            None => return Some(Job::SaveProfile(receiver)),
            Some(Ok(profile)) => super::profile_saved(state, profile),
            Some(Err(reason)) => tracing::warn!(%reason, "provider profile: not kept"),
        },
        Job::LoadLedger(receiver) => match answer(&receiver) {
            None => return Some(Job::LoadLedger(receiver)),
            Some(Ok((evidence, modes))) => {
                if let Some(ledger) = state.activation_ledger.as_mut() {
                    ledger.load(evidence, modes);
                }
                super::restored_ledger(state);
            }
            Some(Err(reason)) => tracing::warn!(%reason, "activation ledger: not read"),
        },
        Job::KeepLedger(receiver) => match answer(&receiver) {
            None => return Some(Job::KeepLedger(receiver)),
            Some(Ok(())) => {}
            Some(Err(reason)) => {
                tracing::warn!(%reason, "activation ledger: a record was not kept");
            }
        },
    }
    None
}

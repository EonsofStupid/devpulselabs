//! The app's backend (plan `backend-postgres` BE1): its worker starts when
//! the library opens, and the status bar's Backend cell shows its health
//! every frame. Nothing here knows the engine; `dpl-backend` does.

use dpl_backend::worker::{Health, Worker};
use dpl_shell::{BackendLight, BackendState, Shell};
use std::path::PathBuf;

/// Where this computer keeps the backend's address: `DPL_BACKEND_HOME` when
/// a drill names one (resolved against the working folder, and never
/// falling back to the operator's backend), else `<state folder>/backend`.
fn home() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("DPL_BACKEND_HOME") {
        return std::path::absolute(PathBuf::from(path)).ok();
    }
    dpl_roots::machine::state_home()
        .ok()
        .map(|home| home.join(dpl_backend::address::FOLDER))
}

/// What the status bar shows for a health.
fn light(health: &Health) -> BackendLight {
    let state = match health {
        Health::Ready { .. } => BackendState::Ready,
        Health::Connecting => BackendState::Connecting,
        Health::Unreachable { .. } => BackendState::NotReachable,
        Health::NotSetUp { .. } => BackendState::NotSetUp,
    };
    BackendLight {
        state,
        detail: health.detail(),
    }
}

/// The worker and the health last shown.
pub(crate) struct BackendCell {
    worker: Worker,
    shown: Option<Health>,
}

impl BackendCell {
    /// Starts the worker; it wakes the window each time the health changes.
    pub(crate) fn start(ctx: &egui::Context) -> Option<Self> {
        let wake = ctx.clone();
        match Worker::start(home(), move || wake.request_repaint()) {
            Ok(worker) => Some(Self {
                worker,
                shown: None,
            }),
            Err(error) => {
                tracing::error!(%error, "the backend did not start");
                None
            }
        }
    }

    /// The worker, for the chat's saved bots.
    pub(crate) fn worker(&self) -> Worker {
        self.worker.clone()
    }

    /// One frame: light the cell, log a change, and pass on Try again.
    pub(crate) fn frame(&mut self, shell: &mut Shell) {
        let health = self.worker.health();
        if self.shown.as_ref() != Some(&health) {
            tracing::info!(state = health.label(), detail = %health.detail(), "backend");
            shell.set_backend(Some(light(&health)));
            self.shown = Some(health);
        }
        if shell.take_backend_retry() {
            self.worker.retry();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_health_has_its_light() {
        let ready = light(&Health::Ready {
            address: "Postgres on 127.0.0.1:57341, database devpulselabs".into(),
            schema: 1,
        });
        assert_eq!(ready.state, BackendState::Ready);
        assert_eq!(
            ready.detail,
            "Postgres on 127.0.0.1:57341, database devpulselabs, schema 1"
        );
        assert_eq!(light(&Health::Connecting).state, BackendState::Connecting);
        let down = light(&Health::Unreachable {
            reason: "it did not answer".into(),
        });
        assert_eq!(
            (down.state, down.detail.as_str()),
            (BackendState::NotReachable, "it did not answer")
        );
        assert_eq!(
            light(&Health::NotSetUp {
                reason: "none".into()
            })
            .state,
            BackendState::NotSetUp
        );
    }
}

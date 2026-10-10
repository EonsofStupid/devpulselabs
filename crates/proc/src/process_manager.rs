use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use crate::quiet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessState {
    Idle,
    Starting,
    Ready,
    Busy,
    Draining,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadyCheck {
    Immediate,
    StdoutContains(String),
    Port(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartPolicy {
    Never,
    OnFailure,
    Retry { max_attempts: u8, delay: Duration },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub id: String,
    pub binary: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub lazy: bool,
    pub auto_start: bool,
    pub ready_check: ReadyCheck,
    pub idle_timeout: Duration,
    pub restart_policy: RestartPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessHandle {
    pub id: String,
    pub pid: Option<u32>,
    pub state: ProcessState,
    pub ready: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessError {
    pub id: String,
    pub message: String,
}

impl std::fmt::Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.id, self.message)
    }
}

impl ProcessError {
    fn new(id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            message: message.into(),
        }
    }
}

pub struct ProcessManager {
    specs: HashMap<String, ProcessSpec>,
    handles: HashMap<String, ProcessHandle>,
    children: HashMap<String, Child>,
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self {
            specs: HashMap::new(),
            handles: HashMap::new(),
            children: HashMap::new(),
        }
    }
}

impl ProcessManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: ProcessSpec) {
        let id = spec.id.clone();
        self.specs.insert(id.clone(), spec);
        self.handles.entry(id.clone()).or_insert_with(|| ProcessHandle {
            id,
            pid: None,
            state: ProcessState::Idle,
            ready: false,
            last_error: None,
        });
    }

    pub fn state(&self, id: &str) -> Option<&ProcessHandle> {
        self.handles.get(id)
    }

    pub fn prepare_command(&self, id: &str) -> Result<Command, ProcessError> {
        let spec = self
            .specs
            .get(id)
            .cloned()
            .ok_or_else(|| ProcessError::new(id, "unknown process capability"))?;

        let mut cmd = Command::new(&spec.binary);
        cmd.args(&spec.args);
        if let Some(cwd) = &spec.cwd {
            cmd.current_dir(cwd);
        }
        for (key, value) in &spec.env {
            cmd.env(key, value);
        }
        quiet(&mut cmd);
        Ok(cmd)
    }

    pub fn register_default(&mut self, id: &str, binary: &str) {
        self.register(ProcessSpec {
            id: id.to_string(),
            binary: binary.to_string(),
            args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            lazy: true,
            auto_start: false,
            ready_check: ReadyCheck::Immediate,
            idle_timeout: Duration::from_secs(30),
            restart_policy: RestartPolicy::OnFailure,
        });
    }

    pub fn activate(&mut self, id: &str) -> Result<ProcessHandle, ProcessError> {
        self.start(id)
    }

    pub fn idle(&mut self, id: &str) -> Result<(), ProcessError> {
        let spec_id = self
            .specs
            .get(id)
            .map(|s| s.id.clone())
            .ok_or_else(|| ProcessError::new(id, "unknown process capability"))?;
        let mut handle = self.handles.get(id).cloned().unwrap_or(ProcessHandle {
            id: spec_id.clone(),
            pid: None,
            state: ProcessState::Idle,
            ready: false,
            last_error: None,
        });

        if let Some(child) = self.children.get_mut(id) {
            let _ = child.kill();
            let _ = child.wait();
        }

        self.children.remove(id);
        handle.state = ProcessState::Idle;
        handle.pid = None;
        handle.ready = false;
        handle.last_error = None;
        self.handles.insert(spec_id, handle);
        Ok(())
    }

    pub fn start(&mut self, id: &str) -> Result<ProcessHandle, ProcessError> {
        let spec = self
            .specs
            .get(id)
            .cloned()
            .ok_or_else(|| ProcessError::new(id, "unknown process capability"))?;

        if let Some(handle) = self.handles.get(id) {
            if matches!(handle.state, ProcessState::Ready | ProcessState::Busy | ProcessState::Starting) {
                return Ok(handle.clone());
            }
        }

        let mut cmd = self.prepare_command(id)?;
        let child = cmd.spawn().map_err(|err| ProcessError::new(id, err.to_string()))?;
        let pid = child.id();

        let handle = ProcessHandle {
            id: spec.id.clone(),
            pid: Some(pid),
            state: ProcessState::Ready,
            ready: matches!(spec.ready_check, ReadyCheck::Immediate),
            last_error: None,
        };

        self.children.insert(spec.id.clone(), child);
        self.handles.insert(spec.id.clone(), handle.clone());
        Ok(handle)
    }

    pub fn stop(&mut self, id: &str) -> Result<(), ProcessError> {
        let spec_id = self
            .specs
            .get(id)
            .map(|s| s.id.clone())
            .ok_or_else(|| ProcessError::new(id, "unknown process capability"))?;
        let handle = self.handles.entry(spec_id.clone()).or_insert(ProcessHandle {
            id: spec_id,
            pid: None,
            state: ProcessState::Stopped,
            ready: false,
            last_error: None,
        });

        if let Some(child) = self.children.get_mut(id) {
            let _ = child.kill();
            let _ = child.wait();
        }

        self.children.remove(id);
        handle.pid = None;
        handle.state = ProcessState::Stopped;
        handle.ready = false;
        handle.last_error = None;
        Ok(())
    }

    pub fn ensure_ready(&mut self, id: &str) -> Result<ProcessHandle, ProcessError> {
        if !self.specs.contains_key(id) {
            self.register(ProcessSpec {
                id: id.to_string(),
                binary: if cfg!(windows) { "cmd".to_string() } else { "true".to_string() },
                args: if cfg!(windows) {
                    vec!["/C".to_string(), "exit 0".to_string()]
                } else {
                    Vec::new()
                },
                cwd: None,
                env: Vec::new(),
                lazy: true,
                auto_start: false,
                ready_check: ReadyCheck::Immediate,
                idle_timeout: Duration::from_secs(30),
                restart_policy: RestartPolicy::OnFailure,
            });
        }

        self.start(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manager_starts_and_stops_a_registered_capability() {
        let mut manager = ProcessManager::new();
        manager.register(ProcessSpec {
            id: "preview".to_string(),
            binary: if cfg!(windows) { "cmd".to_string() } else { "true".to_string() },
            args: if cfg!(windows) {
                vec!["/C".to_string(), "exit 0".to_string()]
            } else {
                Vec::new()
            },
            cwd: None,
            env: Vec::new(),
            lazy: true,
            auto_start: false,
            ready_check: ReadyCheck::Immediate,
            idle_timeout: Duration::from_secs(10),
            restart_policy: RestartPolicy::OnFailure,
        });

        let handle = manager.start("preview").expect("capability should start");
        assert_eq!(handle.state, ProcessState::Ready);
        assert!(handle.pid.is_some());

        manager.stop("preview").expect("capability should stop");
        let stopped = manager.state("preview").expect("record should remain");
        assert_eq!(stopped.state, ProcessState::Stopped);
        assert_eq!(stopped.pid, None);
    }

    #[test]
    fn manager_rejects_unknown_capability() {
        let mut manager = ProcessManager::new();
        let err = manager.start("missing").expect_err("unknown capability should error");
        assert_eq!(err.id, "missing");
        assert!(err.message.contains("unknown process capability"));
    }

    #[test]
    fn manager_activates_and_idles_a_capability() {
        let mut manager = ProcessManager::new();
        manager.register(ProcessSpec {
            id: "preview".to_string(),
            binary: if cfg!(windows) { "cmd".to_string() } else { "true".to_string() },
            args: if cfg!(windows) {
                vec!["/C".to_string(), "timeout 1 >nul".to_string()]
            } else {
                Vec::new()
            },
            cwd: None,
            env: Vec::new(),
            lazy: true,
            auto_start: false,
            ready_check: ReadyCheck::Immediate,
            idle_timeout: Duration::from_secs(10),
            restart_policy: RestartPolicy::OnFailure,
        });

        let active = manager.activate("preview").expect("capability should activate");
        assert_eq!(active.state, ProcessState::Ready);

        manager.idle("preview").expect("capability should idle");
        let idle = manager.state("preview").expect("idle state should exist");
        assert_eq!(idle.state, ProcessState::Idle);
        assert_eq!(idle.pid, None);
    }

    #[test]
    fn manager_idle_is_idempotent_when_registered_but_not_started() {
        let mut manager = ProcessManager::new();
        manager.register_default("preview", if cfg!(windows) { "cmd" } else { "true" });

        manager.idle("preview").expect("idle should be no-op for idle capability");
        manager.idle("preview").expect("repeated idle should remain no-op");

        let state = manager.state("preview").expect("state should exist");
        assert_eq!(state.state, ProcessState::Idle);
        assert_eq!(state.pid, None);
    }

    #[test]
    fn manager_stop_is_idempotent_when_registered_but_not_started() {
        let mut manager = ProcessManager::new();
        manager.register_default("preview", if cfg!(windows) { "cmd" } else { "true" });

        manager.stop("preview").expect("stop should succeed even without child");
        manager.stop("preview").expect("repeated stop should remain stable");

        let state = manager.state("preview").expect("state should exist");
        assert_eq!(state.state, ProcessState::Stopped);
        assert_eq!(state.pid, None);
    }
}

//! The machine-local state folder: what belongs to this computer and never
//! travels with the library (the library pattern: "Machine-local state:
//! outside the library, in the platform's state folder"). This computer's
//! list of libraries (`libraries.json`), project bindings (`chat/`) and the
//! backend's address, secret and own Postgres (`backend/`) live here.
//!
//! - Windows: `%LOCALAPPDATA%\DevPULSE`
//! - Linux: `$XDG_STATE_HOME/devpulse`, else `~/.local/state/devpulse`
//!
//! It is never a relative path and never the working folder.

use std::path::PathBuf;

/// This computer's state folder for DevPULSE.
pub fn state_home() -> Result<PathBuf, String> {
    state_home_from(|key| std::env::var_os(key).map(PathBuf::from))
}

/// [`state_home`], reading the environment through `get`.
pub fn state_home_from(get: impl Fn(&str) -> Option<PathBuf>) -> Result<PathBuf, String> {
    let base = if cfg!(windows) {
        get("LOCALAPPDATA").map(|path| path.join("DevPULSE"))
    } else if cfg!(target_os = "linux") {
        get("XDG_STATE_HOME")
            .or_else(|| get("HOME").map(|path| path.join(".local/state")))
            .map(|path| path.join("devpulse"))
    } else {
        None
    };
    base.filter(|path| path.is_absolute()).ok_or_else(|| {
        "This computer has no state folder for DevPULSE: it needs an absolute \
         LOCALAPPDATA (Windows) or XDG_STATE_HOME or HOME (Linux)."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_folder_is_absolute_or_refused() {
        assert!(state_home_from(|_| None).is_err());
        let relative = |_: &str| Some(PathBuf::from("relative"));
        assert!(state_home_from(relative).is_err());
        let root = std::env::temp_dir().join("machine-state-test");
        let home = state_home_from(|_| Some(root.clone()));
        if cfg!(windows) {
            assert_eq!(home, Ok(root.join("DevPULSE")));
        } else if cfg!(target_os = "linux") {
            assert_eq!(home, Ok(root.join("devpulse")));
        }
    }
}

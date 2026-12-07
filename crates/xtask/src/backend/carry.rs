//! `cargo xtask backend carry-ai <ai-folder>`: the one-time move of the AI
//! stores from their Turso files into the backend (plan `backend-postgres`
//! BE2, §5 "a one-time move copies, verifies, and leaves the old file
//! untouched").
//!
//! - The files `<ai-folder>/chat/provider-profiles.db` and `accounts.db`
//!   (and their write-ahead logs) are copied to a scratch folder first; only
//!   the copy is opened, so the originals are never written.
//! - Only what the backend lacks is added: a profile key it does not hold,
//!   evidence older than none or than its own, a mode it has none of. A
//!   second run adds nothing.
//! - Every moved row is read back from the backend and compared.
//!
//! Turso stays in the workspace until BE4; this developer command is its
//! last reader for the AI stores.

use dpl_ai_accounts::{AccountStore, ActivationEvidence, EvidenceState, LedgerWrite};
use dpl_ai_core::approval::PermissionMode;
use dpl_ai_profiles::{
    ProfileStore, ProviderConfigurationKind, ProviderProfile, ProviderProfileDraft,
    ProviderProfileKey,
};
use std::path::{Path, PathBuf};
use turso::Value;

/// The accounts file's two tables: evidence, and permission modes.
type Accounts = (Vec<ActivationEvidence>, Vec<(String, PermissionMode)>);

/// What one run moved and kept.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Carried {
    pub(super) profiles: (usize, usize),
    pub(super) evidence: (usize, usize),
    pub(super) modes: (usize, usize),
}

fn text(row: &turso::Row, index: usize) -> Option<String> {
    match row.get_value(index).ok()? {
        Value::Text(value) => Some(value),
        _ => None,
    }
}

fn integer(row: &turso::Row, index: usize) -> Option<i64> {
    match row.get_value(index).ok()? {
        Value::Integer(value) => Some(value),
        _ => None,
    }
}

/// Copies a database and its logs into `scratch`; the copy's path, or
/// `None` when there is no database.
fn copy(source: &Path, scratch: &Path) -> Result<Option<PathBuf>, String> {
    if !source.is_file() {
        return Ok(None);
    }
    std::fs::create_dir_all(scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let name = source.file_name().ok_or("a database without a name")?;
    let target = scratch.join(name);
    for suffix in ["", "-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{suffix}", source.display()));
        if from.is_file() {
            let to = PathBuf::from(format!("{}{suffix}", target.display()));
            std::fs::copy(&from, &to).map_err(|e| format!("{}: {e}", from.display()))?;
        }
    }
    Ok(Some(target))
}

async fn rows(path: &Path, sql: &str) -> Result<Vec<turso::Row>, String> {
    let database = turso::Builder::new_local(&path.to_string_lossy())
        .build()
        .await
        .map_err(|e| e.to_string())?;
    let connection = database.connect().map_err(|e| e.to_string())?;
    let mut found = connection.query(sql, ()).await.map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    while let Some(row) = found.next().await.map_err(|e| e.to_string())? {
        all.push(row);
    }
    Ok(all)
}

fn read_profiles(
    runtime: &tokio::runtime::Runtime,
    path: &Path,
) -> Result<Vec<ProviderProfile>, String> {
    let found = runtime.block_on(rows(
        path,
        "SELECT profile_key, kind, display_name, endpoint, model
         FROM chat_provider_profiles ORDER BY updated_at_ms, profile_key",
    ))?;
    found
        .iter()
        .map(|row| {
            let kind_text = text(row, 1).unwrap_or_default();
            let kind = ProviderConfigurationKind::parse(&kind_text)
                .ok_or_else(|| format!("a profile has the unknown kind `{kind_text}`"))?;
            let key = ProviderProfileKey::new(text(row, 0).unwrap_or_default())
                .map_err(|e| e.to_string())?;
            ProviderProfile::from_draft(
                key,
                ProviderProfileDraft {
                    kind,
                    display_name: text(row, 2).unwrap_or_default(),
                    endpoint: text(row, 3).unwrap_or_default(),
                    model: text(row, 4).unwrap_or_default(),
                },
            )
            .map_err(|e| e.to_string())
        })
        .collect()
}

fn read_accounts(runtime: &tokio::runtime::Runtime, path: &Path) -> Result<Accounts, String> {
    let evidence = runtime
        .block_on(rows(
            path,
            "SELECT provider_id, attempt_id, state, client_version, auth_method,
                    validated_at_ms, failure_class, updated_at_ms
             FROM chat_provider_activation ORDER BY provider_id",
        ))?
        .iter()
        .map(|row| {
            let state = text(row, 2).unwrap_or_default();
            Ok(ActivationEvidence {
                provider_id: text(row, 0).unwrap_or_default(),
                attempt_id: integer(row, 1).and_then(|id| u64::try_from(id).ok()),
                state: EvidenceState::parse(&state)
                    .ok_or_else(|| format!("an activation has the unknown state `{state}`"))?,
                client_version: text(row, 3).unwrap_or_default(),
                auth_method: text(row, 4).unwrap_or_default(),
                validated_at_ms: integer(row, 5).and_then(|ms| u64::try_from(ms).ok()),
                failure_class: text(row, 6),
                updated_at_ms: integer(row, 7)
                    .and_then(|ms| u64::try_from(ms).ok())
                    .unwrap_or(0),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let modes = runtime
        .block_on(rows(
            path,
            "SELECT provider_id, permission_mode FROM chat_provider_settings ORDER BY provider_id",
        ))?
        .iter()
        .map(|row| {
            let mode = text(row, 1).unwrap_or_default();
            Ok((
                text(row, 0).unwrap_or_default(),
                PermissionMode::parse(&mode).ok_or_else(|| {
                    format!("a provider has the unknown permission mode `{mode}`")
                })?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((evidence, modes))
}

/// Moves what the backend lacks from `ai_folder`'s Turso files, then
/// checks every moved row in the backend.
pub(super) fn carry(
    backend: &mut dpl_backend::Backend,
    ai_folder: &Path,
    scratch: &Path,
) -> Result<Carried, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| e.to_string())?;
    let chat = ai_folder.join("chat");
    let mut carried = Carried::default();

    if let Some(copy) = copy(&chat.join("provider-profiles.db"), scratch)? {
        let found = read_profiles(&runtime, &copy)?;
        let held = backend.profiles().profiles()?;
        let missing: Vec<&ProviderProfile> = found
            .iter()
            .filter(|profile| !held.iter().any(|h| h.key == profile.key))
            .collect();
        for profile in &missing {
            backend.profiles().save(profile)?;
        }
        let now = backend.profiles().profiles()?;
        for profile in &found {
            if !now.contains(profile) && missing.iter().any(|m| m.key == profile.key) {
                return Err(format!("profile {} did not arrive as it was", profile.key));
            }
        }
        carried.profiles = (found.len(), missing.len());
    }

    if let Some(copy) = copy(&chat.join("accounts.db"), scratch)? {
        let (found, modes) = read_accounts(&runtime, &copy)?;
        let held = backend.accounts().evidence()?;
        let missing: Vec<&ActivationEvidence> = found
            .iter()
            .filter(|old| {
                !held.iter().any(|h| {
                    h.provider_id == old.provider_id && h.updated_at_ms >= old.updated_at_ms
                })
            })
            .collect();
        for evidence in &missing {
            backend
                .accounts()
                .write(&LedgerWrite::Evidence((*evidence).clone()))?;
        }
        let now = backend.accounts().evidence()?;
        for evidence in &missing {
            if !now.contains(evidence) {
                return Err(format!(
                    "{}'s activation evidence did not arrive as it was",
                    evidence.provider_id
                ));
            }
        }
        carried.evidence = (found.len(), missing.len());

        let held_modes = backend.accounts().permission_modes()?;
        let missing_modes: Vec<&(String, PermissionMode)> = modes
            .iter()
            .filter(|(provider, _)| !held_modes.iter().any(|(held, _)| held == provider))
            .collect();
        for (provider_id, mode) in &missing_modes {
            backend.accounts().write(&LedgerWrite::PermissionMode {
                provider_id: provider_id.clone(),
                mode: *mode,
            })?;
        }
        let now_modes = backend.accounts().permission_modes()?;
        for mode in &missing_modes {
            if !now_modes.contains(mode) {
                return Err(format!("{}'s permission mode did not arrive", mode.0));
            }
        }
        carried.modes = (modes.len(), missing_modes.len());
    }
    Ok(carried)
}

//! A database of its own for one test or one drill (plan `backend-postgres`
//! §3.8): made on the given server when created, dropped when let go. A
//! scratch database never shares a name, so tests run side by side and a
//! drill never touches the operator's own records.

use crate::address::{Address, Secret};
use crate::BackendError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Every scratch database's name starts with this.
pub const PREFIX: &str = "dpl_scratch_";

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A database made for one use. Dropping it drops the database.
pub struct Scratch {
    admin: Address,
    secret: Secret,
    name: String,
}

/// `label` reduced to what a database name may hold, short enough that the
/// whole name stays under Postgres's 63-byte limit.
fn clean(label: &str) -> String {
    label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .take(16)
        .collect()
}

impl Scratch {
    /// Makes a fresh, empty database on the server `admin` names. The admin
    /// user must be allowed to create databases.
    pub fn create(admin: &Address, secret: &Secret, label: &str) -> Result<Self, BackendError> {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis());
        let name = format!(
            "{PREFIX}{}_{}_{stamp}_{}",
            clean(label),
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let mut client = crate::connect(admin, secret)?;
        // A database name cannot be a query parameter; `name` holds only
        // [a-z0-9_], built above.
        client
            .batch_execute(&format!("create database {name}"))
            .map_err(|error| BackendError::Query {
                reason: crate::plain(&error),
            })?;
        Ok(Self {
            admin: admin.clone(),
            secret: secret.clone(),
            name,
        })
    }

    /// Where the scratch database answers.
    pub fn address(&self) -> Address {
        self.admin.with_database(&self.name)
    }

    pub fn secret(&self) -> &Secret {
        &self.secret
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Keeps the database past this process, for a drill run in another
    /// one; [`drop_kept`] removes it after.
    pub fn keep(self) -> Address {
        let kept = std::mem::ManuallyDrop::new(self);
        kept.admin.with_database(&kept.name)
    }
}

/// Drops a database [`Scratch::keep`] kept. Anything not named as a scratch
/// database is refused.
pub fn drop_kept(admin: &Address, secret: &Secret, name: &str) -> Result<(), BackendError> {
    let safe = name.strip_prefix(PREFIX).is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    });
    if !safe {
        return Err(BackendError::Query {
            reason: format!("`{name}` is not a scratch database; it is never dropped"),
        });
    }
    let mut client = crate::connect(admin, secret)?;
    client
        .batch_execute(&format!("drop database if exists {name} with (force)"))
        .map_err(|error| BackendError::Query {
            reason: crate::plain(&error),
        })
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let dropped = crate::connect(&self.admin, &self.secret).and_then(|mut client| {
            client
                .batch_execute(&format!(
                    "drop database if exists {} with (force)",
                    self.name
                ))
                .map_err(|error| BackendError::Query {
                    reason: crate::plain(&error),
                })
        });
        if let Err(error) = dropped {
            eprintln!(
                "dpl-backend: scratch database {} was not dropped: {error}",
                self.name
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_scratch_database_is_ever_dropped() {
        let admin = Address::installed("127.0.0.1", 1, "devpulselabs", "devpulselabs");
        let refused = drop_kept(&admin, &Secret::new("x"), "devpulselabs").unwrap_err();
        assert!(refused.to_string().contains("never dropped"));
        assert!(drop_kept(&admin, &Secret::new("x"), "dpl_scratch_x; drop database y").is_err());
    }

    #[test]
    fn a_label_becomes_a_safe_name_part() {
        assert_eq!(clean("Bots & Tasks!"), "bots___tasks_");
        assert_eq!(clean("x".repeat(40).as_str()).len(), 16);
    }
}

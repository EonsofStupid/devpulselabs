//! Saved bots' store: `dpl_ai_core::bots::BotStore` on Postgres (`ai.bots`,
//! `ai.bot_tasks`; migration `V0003__ai`).

use dpl_ai_core::bots::{Bot, BotDraft, BotStore};
use postgres::error::SqlState;
use uuid::Uuid;

fn refused(error: &postgres::Error) -> String {
    if error.code() == Some(&SqlState::FOREIGN_KEY_VIOLATION) {
        return "Something this bot points at is gone: its provider profile or its kind of \
                work. Choose again and save."
            .to_owned();
    }
    format!("The backend refused it: {}", crate::plain(error))
}

fn id(text: &str, what: &str) -> Result<Uuid, String> {
    Uuid::parse_str(text).map_err(|_| format!("`{text}` is not a {what} id"))
}

/// Saved bots, read and written through one backend connection.
pub struct Bots<'a> {
    pub(crate) client: &'a mut postgres::Client,
}

impl BotStore for Bots<'_> {
    fn bots(&mut self) -> Result<Vec<Bot>, String> {
        let mut bots: Vec<Bot> = self
            .client
            .query(
                "select id, name, provider_id, provider_profile_key, instructions,
                        example_role, boundary_id
                 from ai.bots order by created_at, id",
                &[],
            )
            .map_err(|e| refused(&e))?
            .iter()
            .map(|row| Bot {
                id: row.get::<_, Uuid>(0).to_string(),
                draft: BotDraft {
                    name: row.get(1),
                    provider: row.get(2),
                    profile: row.get(3),
                    instructions: row.get(4),
                    example_role: row.get(5),
                    boundary: row.get::<_, Uuid>(6).to_string(),
                    tasks: Vec::new(),
                },
            })
            .collect();
        let links = self
            .client
            .query(
                "select bot_id, task_id from ai.bot_tasks order by bot_id, position",
                &[],
            )
            .map_err(|e| refused(&e))?;
        for row in &links {
            let bot_id = row.get::<_, Uuid>(0).to_string();
            if let Some(bot) = bots.iter_mut().find(|bot| bot.id == bot_id) {
                bot.draft.tasks.push(row.get::<_, Uuid>(1).to_string());
            }
        }
        Ok(bots)
    }

    fn save(&mut self, bot_id: Option<&str>, draft: &BotDraft) -> Result<Bot, String> {
        draft.validate()?;
        let draft = draft.tidy();
        let boundary = id(&draft.boundary, "boundary")?;
        let tasks = draft
            .tasks
            .iter()
            .map(|task| id(task, "task"))
            .collect::<Result<Vec<Uuid>, String>>()?;
        let bot = match bot_id {
            Some(text) => id(text, "bot")?,
            None => Uuid::now_v7(),
        };
        let mut transaction = self.client.transaction().map_err(|e| refused(&e))?;
        let inside: i64 = transaction
            .query_one(
                "select count(*) from work.tasks where boundary_id = $1 and id = any($2)",
                &[&boundary, &tasks],
            )
            .map_err(|e| refused(&e))?
            .get(0);
        if usize::try_from(inside).ok() != Some(tasks.len()) {
            return Err("A task you chose is not part of this bot's kind of work.".to_owned());
        }
        let fields: [&(dyn postgres::types::ToSql + Sync); 7] = [
            &bot,
            &draft.name,
            &draft.provider,
            &draft.profile,
            &draft.instructions,
            &draft.example_role,
            &boundary,
        ];
        let written = if bot_id.is_some() {
            transaction.execute(
                "update ai.bots set name = $2, provider_id = $3, provider_profile_key = $4,
                        instructions = $5, example_role = $6, boundary_id = $7,
                        updated_at = now()
                 where id = $1",
                &fields,
            )
        } else {
            transaction.execute(
                "insert into ai.bots (id, name, provider_id, provider_profile_key,
                                      instructions, example_role, boundary_id)
                 values ($1, $2, $3, $4, $5, $6, $7)",
                &fields,
            )
        }
        .map_err(|e| refused(&e))?;
        if written == 0 {
            return Err("That bot was deleted; save it as a new bot.".to_owned());
        }
        transaction
            .execute("delete from ai.bot_tasks where bot_id = $1", &[&bot])
            .map_err(|e| refused(&e))?;
        for (position, task) in (0..).zip(&tasks) {
            let position: i32 = position;
            transaction
                .execute(
                    "insert into ai.bot_tasks (bot_id, task_id, position) values ($1, $2, $3)",
                    &[&bot, task, &position],
                )
                .map_err(|e| refused(&e))?;
        }
        transaction.commit().map_err(|e| refused(&e))?;
        Ok(Bot {
            id: bot.to_string(),
            draft,
        })
    }

    fn delete(&mut self, bot_id: &str) -> Result<(), String> {
        let bot = id(bot_id, "bot")?;
        self.client
            .execute("delete from ai.bots where id = $1", &[&bot])
            .map_err(|e| refused(&e))?;
        Ok(())
    }
}

/// Provider profiles' store: `dpl_ai_profiles::ProfileStore` on Postgres
/// (`ai.provider_profiles`).
pub struct Profiles<'a> {
    pub(crate) client: &'a mut postgres::Client,
}

impl dpl_ai_profiles::ProfileStore for Profiles<'_> {
    fn profiles(&mut self) -> Result<Vec<dpl_ai_profiles::ProviderProfile>, String> {
        use dpl_ai_profiles::{ProviderConfigurationKind, ProviderProfile, ProviderProfileKey};
        self.client
            .query(
                "select key, kind, display_name, endpoint, model
                 from ai.provider_profiles order by updated_at, key",
                &[],
            )
            .map_err(|e| refused(&e))?
            .iter()
            .map(|row| {
                let kind: String = row.get(1);
                Ok(ProviderProfile {
                    key: ProviderProfileKey::new(row.get::<_, String>(0))
                        .map_err(|error| error.to_string())?,
                    kind: ProviderConfigurationKind::parse(&kind)
                        .ok_or_else(|| format!("a profile has the unknown kind `{kind}`"))?,
                    display_name: row.get(2),
                    endpoint: row.get(3),
                    model: row.get(4),
                })
            })
            .collect()
    }

    fn save(&mut self, profile: &dpl_ai_profiles::ProviderProfile) -> Result<(), String> {
        self.client
            .execute(
                "insert into ai.provider_profiles (key, kind, display_name, endpoint, model)
                 values ($1, $2, $3, $4, $5)
                 on conflict (key) do update set kind = excluded.kind,
                     display_name = excluded.display_name, endpoint = excluded.endpoint,
                     model = excluded.model, updated_at = now()",
                &[
                    &profile.key.as_str(),
                    &profile.kind.as_str(),
                    &profile.display_name,
                    &profile.endpoint,
                    &profile.model,
                ],
            )
            .map_err(|e| refused(&e))?;
        Ok(())
    }
}

/// Activation evidence and permission modes: `dpl_ai_accounts::AccountStore`
/// on Postgres (`ai.provider_activations`, `ai.provider_settings`). Times
/// are kept as `timestamptz`; the ledger speaks milliseconds.
pub struct Accounts<'a> {
    pub(crate) client: &'a mut postgres::Client,
}

fn to_time(ms: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms)
}

fn to_ms(time: std::time::SystemTime) -> u64 {
    time.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

impl dpl_ai_accounts::AccountStore for Accounts<'_> {
    fn evidence(&mut self) -> Result<Vec<dpl_ai_accounts::ActivationEvidence>, String> {
        use dpl_ai_accounts::{ActivationEvidence, EvidenceState};
        self.client
            .query(
                "select provider_id, attempt_id, state, client_version, auth_method,
                        validated_at, failure_class, updated_at
                 from ai.provider_activations order by provider_id",
                &[],
            )
            .map_err(|e| refused(&e))?
            .iter()
            .map(|row| {
                let state: String = row.get(2);
                Ok(ActivationEvidence {
                    provider_id: row.get(0),
                    attempt_id: row
                        .get::<_, Option<i64>>(1)
                        .and_then(|id| u64::try_from(id).ok()),
                    state: EvidenceState::parse(&state)
                        .ok_or_else(|| format!("an activation has the unknown state `{state}`"))?,
                    client_version: row.get(3),
                    auth_method: row.get(4),
                    validated_at_ms: row.get::<_, Option<std::time::SystemTime>>(5).map(to_ms),
                    failure_class: row.get(6),
                    updated_at_ms: to_ms(row.get(7)),
                })
            })
            .collect()
    }

    fn permission_modes(
        &mut self,
    ) -> Result<Vec<(String, dpl_ai_core::approval::PermissionMode)>, String> {
        let mut modes = Vec::new();
        for row in self
            .client
            .query(
                "select provider_id, permission_mode from ai.provider_settings order by provider_id",
                &[],
            )
            .map_err(|e| refused(&e))?
        {
            let text: String = row.get(1);
            let mode = dpl_ai_core::approval::PermissionMode::parse(&text)
                .ok_or_else(|| format!("a provider has the unknown permission mode `{text}`"))?;
            modes.push((row.get(0), mode));
        }
        Ok(modes)
    }

    fn write(&mut self, write: &dpl_ai_accounts::LedgerWrite) -> Result<(), String> {
        match write {
            dpl_ai_accounts::LedgerWrite::Evidence(evidence) => {
                let attempt = evidence.attempt_id.and_then(|id| i64::try_from(id).ok());
                self.client.execute(
                    "insert into ai.provider_activations (provider_id, attempt_id, state,
                         client_version, auth_method, validated_at, failure_class, updated_at)
                     values ($1, $2, $3, $4, $5, $6, $7, $8)
                     on conflict (provider_id) do update set attempt_id = excluded.attempt_id,
                         state = excluded.state, client_version = excluded.client_version,
                         auth_method = excluded.auth_method, validated_at = excluded.validated_at,
                         failure_class = excluded.failure_class, updated_at = excluded.updated_at",
                    &[
                        &evidence.provider_id,
                        &attempt,
                        &evidence.state.as_str(),
                        &evidence.client_version,
                        &evidence.auth_method,
                        &evidence.validated_at_ms.map(to_time),
                        &evidence.failure_class,
                        &to_time(evidence.updated_at_ms),
                    ],
                )
            }
            dpl_ai_accounts::LedgerWrite::PermissionMode { provider_id, mode } => {
                self.client.execute(
                    "insert into ai.provider_settings (provider_id, permission_mode)
                     values ($1, $2)
                     on conflict (provider_id) do update set
                         permission_mode = excluded.permission_mode, updated_at = now()",
                    &[provider_id, &mode.as_str()],
                )
            }
        }
        .map_err(|e| refused(&e))?;
        Ok(())
    }
}

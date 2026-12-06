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

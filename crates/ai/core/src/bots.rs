//! Saved bots (plan `backend-postgres` §3.5): an AI the operator set up
//! once and keeps until they delete it. A bot names its provider (and, for
//! a local or custom AI, which profile), its instructions, the example role
//! it started from, its boundary in the work taxonomy and any of that
//! boundary's tasks.
//!
//! This module is the port and its records. `dpl-backend` implements
//! [`BotStore`]; nothing here does IO.

/// The longest name a bot may have, in characters.
pub const MAX_NAME_CHARS: usize = 64;
/// The longest instructions a bot may have, in characters.
pub const MAX_INSTRUCTIONS_CHARS: usize = 16_000;

/// A bot as the operator edits it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BotDraft {
    pub name: String,
    /// The provider's id (`claude`, `codex`, `local`…).
    pub provider: String,
    /// The provider profile's key, for a local or custom AI.
    pub profile: Option<String>,
    pub instructions: String,
    /// The built-in role it started from (`dpl.role/1` id), if any.
    pub example_role: Option<String>,
    /// Its boundary in the work taxonomy.
    pub boundary: String,
    /// Tasks of that boundary it is for; may be empty.
    pub tasks: Vec<String>,
}

/// A saved bot: its id and what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bot {
    pub id: String,
    pub draft: BotDraft,
}

fn has_control(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
}

impl BotDraft {
    /// The draft with surrounding space trimmed and duplicate tasks removed.
    pub fn tidy(&self) -> Self {
        let mut tasks: Vec<String> = Vec::new();
        for task in &self.tasks {
            if !tasks.contains(task) {
                tasks.push(task.clone());
            }
        }
        Self {
            name: self.name.trim().to_owned(),
            provider: self.provider.trim().to_owned(),
            profile: self
                .profile
                .as_deref()
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_owned),
            instructions: self.instructions.trim().to_owned(),
            example_role: self
                .example_role
                .as_deref()
                .map(str::trim)
                .filter(|role| !role.is_empty())
                .map(str::to_owned),
            boundary: self.boundary.trim().to_owned(),
            tasks,
        }
    }

    /// What is missing or wrong, in the operator's words; `Ok` when it can
    /// be saved. Checks the tidied draft.
    pub fn validate(&self) -> Result<(), String> {
        let draft = self.tidy();
        if draft.name.is_empty() {
            return Err("Give your bot a name.".to_owned());
        }
        if draft.name.chars().count() > MAX_NAME_CHARS
            || has_control(&draft.name)
            || draft.name.contains('\n')
        {
            return Err(format!(
                "A bot's name is one line of at most {MAX_NAME_CHARS} characters."
            ));
        }
        if draft.provider.is_empty() {
            return Err("Choose which AI runs this bot.".to_owned());
        }
        if draft.instructions.is_empty() {
            return Err("Write the bot's instructions.".to_owned());
        }
        if draft.instructions.chars().count() > MAX_INSTRUCTIONS_CHARS
            || has_control(&draft.instructions)
        {
            return Err(format!(
                "Instructions are plain text of at most {MAX_INSTRUCTIONS_CHARS} characters."
            ));
        }
        if draft.boundary.is_empty() {
            return Err("Choose the kind of work this bot is for.".to_owned());
        }
        Ok(())
    }
}

/// The port: what saved bots need from a store. Errors are in plain words,
/// for the operator.
pub trait BotStore {
    /// Every saved bot, oldest first.
    fn bots(&mut self) -> Result<Vec<Bot>, String>;
    /// Saves a new bot (`id` is `None`) or replaces one. The store checks
    /// that its tasks belong to its boundary.
    fn save(&mut self, id: Option<&str>, draft: &BotDraft) -> Result<Bot, String>;
    /// Deletes a bot. Its chats keep their history.
    fn delete(&mut self, id: &str) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> BotDraft {
        BotDraft {
            name: "  Episode editor ".into(),
            provider: "claude".into(),
            profile: Some("  ".into()),
            instructions: "Cut tight.\nKeep the jokes.".into(),
            example_role: None,
            boundary: "b1".into(),
            tasks: vec!["t1".into(), "t1".into(), "t2".into()],
        }
    }

    #[test]
    fn a_tidy_draft_saves_and_says_what_is_missing() {
        let tidy = draft().tidy();
        assert_eq!(tidy.name, "Episode editor");
        assert_eq!(tidy.profile, None);
        assert_eq!(tidy.tasks, ["t1", "t2"]);
        assert!(draft().validate().is_ok());
        let missing = |edit: fn(&mut BotDraft)| {
            let mut d = draft();
            edit(&mut d);
            d.validate().expect_err("refused")
        };
        assert_eq!(missing(|d| d.name = " ".into()), "Give your bot a name.");
        assert_eq!(
            missing(|d| d.provider.clear()),
            "Choose which AI runs this bot."
        );
        assert_eq!(
            missing(|d| d.instructions = "\n".into()),
            "Write the bot's instructions."
        );
        assert_eq!(
            missing(|d| d.boundary.clear()),
            "Choose the kind of work this bot is for."
        );
        assert!(missing(|d| d.name = "x".repeat(65)).contains("64"));
        assert!(missing(|d| d.name = "two\nlines".into()).contains("one line"));
    }
}

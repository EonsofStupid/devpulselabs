//! The fold round (plan `ai-folder` §4.5): one question a coding AI puts to
//! the operator, kept as data with every step in order.
//!
//! The AI asks, with an example. The operator picks a choice, edits the
//! example and sends it, or approves it as it stands. The AI folds the edits
//! into one version, which the operator approves or edits again. A
//! permission round is the same card with a read-only example: the tool's
//! input, allowed or denied.
//!
//! The steps are checked here, so no window and no server can record an
//! answer the card never offered, or approve text the operator never saw.

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::{check_schema, Scope, MAX_LABEL_BYTES};

/// The document's version (`.ai/patterns/documents.md`). A newer major is
/// refused, never guessed at.
pub const FOLD_ROUND_SCHEMA: &str = "dpl.fold-round/1";
/// An example or a folded version may be a whole document (a pattern runs
/// to about 60 lines), so it is bounded more widely than a card's labels.
pub const MAX_FOLD_TEXT_BYTES: usize = 64 * 1024;
pub const MAX_FOLD_CHOICES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FoldKind {
    /// A question, with an example the operator may edit.
    Question,
    /// Text proposed for `requirements.md`. The requirements guard (A3)
    /// accepts an edit only with an approved round of this kind.
    Requirement,
    /// A host's permission prompt. The example is the tool's input, and it
    /// is read-only: the operator allows or denies it as it stands.
    Permission,
}

impl FoldKind {
    /// Whether the operator may edit the example and send it back.
    pub const fn editable(self) -> bool {
        !matches!(self, Self::Permission)
    }
}

/// One step, in the order it happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "kebab-case")]
pub enum FoldStep {
    /// The AI asks.
    Ask {
        question: String,
        choices: Vec<String>,
        example: String,
        /// The scopes an allowance may take; empty for a plain yes or no.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        scopes: Vec<Scope>,
    },
    /// The operator answers: the choice picked, the example as edited, and
    /// a note.
    Answer {
        choice: Option<usize>,
        text: String,
        note: String,
    },
    /// The AI's one folded version of the answer.
    Final { text: String },
    /// The operator approves the text in front of them, within one of the
    /// offered scopes when the round offers any.
    Approve {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope: Option<Scope>,
    },
    /// The operator says no. For a permission, this is the denial.
    Reject { note: String },
    /// The window closed before a verdict.
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimedStep {
    /// Milliseconds since the Unix epoch.
    pub at_ms: u64,
    #[serde(flatten)]
    pub step: FoldStep,
}

/// Where a round stands, read from its last step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldStage {
    /// Waiting for the operator's answer.
    Asked,
    /// Waiting for the AI's folded version.
    Answered,
    /// Waiting for the operator's verdict on the folded version.
    Folded,
    Approved,
    Rejected,
    Closed,
}

impl FoldStage {
    pub const fn is_done(self) -> bool {
        matches!(self, Self::Approved | Self::Rejected | Self::Closed)
    }

    /// Whether the operator, not the AI, has the next move.
    pub const fn operator_turn(self) -> bool {
        matches!(self, Self::Asked | Self::Folded)
    }
}

/// What the AI asks, before it becomes a round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldAsk {
    pub id: String,
    pub kind: FoldKind,
    /// Which coding AI asks: `claude` or `cursor`.
    pub host: String,
    pub session: String,
    pub question: String,
    pub choices: Vec<String>,
    pub example: String,
    /// The scopes an allowance may take; empty for a plain yes or no.
    pub scopes: Vec<Scope>,
}

/// One round, as `.ai/fold/<id>.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoldRound {
    pub schema: String,
    pub id: String,
    pub kind: FoldKind,
    /// Which coding AI asked: `claude` or `cursor`.
    pub host: String,
    pub session: String,
    steps: Vec<TimedStep>,
    /// Set once the requirements guard has spent this round (A3).
    #[serde(default)]
    pub used: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldError {
    Empty(&'static str),
    TooLong {
        field: &'static str,
        bytes: usize,
        limit: usize,
    },
    TooManyChoices(usize),
    UnknownChoice(usize),
    /// The step is not one the round's stage allows.
    OutOfTurn {
        stage: FoldStage,
        step: &'static str,
    },
    /// An approval named text other than what the operator was shown.
    NotShown,
    /// An approval's scope was not one the round offered.
    UnknownScope(Option<Scope>),
    Newer(u32),
    WrongFormat(String),
    NoAsk,
    Parse(String),
}

impl fmt::Display for FoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty(field) => write!(f, "the {field} is empty"),
            Self::TooLong {
                field,
                bytes,
                limit,
            } => write!(f, "the {field} is {bytes} bytes; the limit is {limit}"),
            Self::TooManyChoices(count) => {
                write!(f, "{count} choices; a card holds {MAX_FOLD_CHOICES}")
            }
            Self::UnknownChoice(index) => write!(f, "choice {index} was never offered"),
            Self::OutOfTurn { stage, step } => {
                write!(f, "a round that is {stage:?} cannot take a `{step}` step")
            }
            Self::NotShown => write!(f, "the approval names text the operator was not shown"),
            Self::UnknownScope(scope) => write!(f, "the scope {scope:?} was not offered"),
            Self::Newer(major) => write!(
                f,
                "this round is version {major}; this build reads {FOLD_ROUND_SCHEMA}"
            ),
            Self::WrongFormat(schema) => write!(f, "`{schema}` is not {FOLD_ROUND_SCHEMA}"),
            Self::NoAsk => write!(f, "the round does not start with its question"),
            Self::Parse(error) => write!(f, "the round does not parse: {error}"),
        }
    }
}

impl std::error::Error for FoldError {}

fn bounded(field: &'static str, text: &str, limit: usize) -> Result<(), FoldError> {
    if text.len() > limit {
        return Err(FoldError::TooLong {
            field,
            bytes: text.len(),
            limit,
        });
    }
    Ok(())
}

fn label(field: &'static str, text: &str) -> Result<(), FoldError> {
    if text.trim().is_empty() {
        return Err(FoldError::Empty(field));
    }
    bounded(field, text, MAX_LABEL_BYTES)
}

impl FoldStep {
    const fn name(&self) -> &'static str {
        match self {
            Self::Ask { .. } => "ask",
            Self::Answer { .. } => "answer",
            Self::Final { .. } => "final",
            Self::Approve { .. } => "approve",
            Self::Reject { .. } => "reject",
            Self::Close => "close",
        }
    }
}

impl FoldRound {
    /// Opens a round with its question, asked at `at_ms`.
    pub fn ask(ask: FoldAsk, at_ms: u64) -> Result<Self, FoldError> {
        label("id", &ask.id)?;
        label("question", &ask.question)?;
        if ask.choices.len() > MAX_FOLD_CHOICES {
            return Err(FoldError::TooManyChoices(ask.choices.len()));
        }
        for choice in &ask.choices {
            label("choice", choice)?;
        }
        bounded("example", &ask.example, MAX_FOLD_TEXT_BYTES)?;
        Ok(Self {
            schema: FOLD_ROUND_SCHEMA.to_owned(),
            id: ask.id,
            kind: ask.kind,
            host: ask.host,
            session: ask.session,
            steps: vec![TimedStep {
                at_ms,
                step: FoldStep::Ask {
                    question: ask.question,
                    choices: ask.choices,
                    example: ask.example,
                    scopes: ask.scopes,
                },
            }],
            used: false,
        })
    }

    /// Reads a round, refusing a newer version or another format.
    pub fn from_json(text: &str) -> Result<Self, FoldError> {
        #[derive(Deserialize)]
        struct Schema {
            schema: String,
        }
        let schema: Schema =
            serde_json::from_str(text).map_err(|error| FoldError::Parse(error.to_string()))?;
        check_schema(&schema.schema, FOLD_ROUND_SCHEMA).map_err(|(newer, found)| match newer {
            Some(major) => FoldError::Newer(major),
            None => FoldError::WrongFormat(found),
        })?;
        let round: Self =
            serde_json::from_str(text).map_err(|error| FoldError::Parse(error.to_string()))?;
        if !matches!(
            round.steps.first().map(|step| &step.step),
            Some(FoldStep::Ask { .. })
        ) {
            return Err(FoldError::NoAsk);
        }
        Ok(round)
    }

    pub fn steps(&self) -> &[TimedStep] {
        &self.steps
    }

    pub fn question(&self) -> &str {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { question, .. }) => question,
            _ => "",
        }
    }

    pub fn choices(&self) -> &[String] {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { choices, .. }) => choices,
            _ => &[],
        }
    }

    /// The scopes an allowance may take; empty for a plain yes or no.
    pub fn scopes(&self) -> &[Scope] {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { scopes, .. }) => scopes,
            _ => &[],
        }
    }

    /// The scope the operator approved, once the round is approved.
    pub fn approved_scope(&self) -> Option<Scope> {
        match self.steps.last().map(|step| &step.step) {
            Some(FoldStep::Approve { scope, .. }) => *scope,
            _ => None,
        }
    }

    pub fn example(&self) -> &str {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { example, .. }) => example,
            _ => "",
        }
    }

    pub fn stage(&self) -> FoldStage {
        match self.steps.last().map(|step| &step.step) {
            Some(FoldStep::Answer { .. }) => FoldStage::Answered,
            Some(FoldStep::Final { .. }) => FoldStage::Folded,
            Some(FoldStep::Approve { .. }) => FoldStage::Approved,
            Some(FoldStep::Reject { .. }) => FoldStage::Rejected,
            Some(FoldStep::Close) => FoldStage::Closed,
            Some(FoldStep::Ask { .. }) | None => FoldStage::Asked,
        }
    }

    /// The text in front of the operator: the folded version once there is
    /// one, else the newest answer, else the example.
    pub fn current_text(&self) -> &str {
        for step in self.steps.iter().rev() {
            match &step.step {
                FoldStep::Final { text } | FoldStep::Answer { text, .. } => return text,
                FoldStep::Ask { example, .. } => return example,
                _ => {}
            }
        }
        ""
    }

    /// The newest answer, if the operator has sent one.
    pub fn last_answer(&self) -> Option<(Option<usize>, &str, &str)> {
        self.steps.iter().rev().find_map(|step| match &step.step {
            FoldStep::Answer { choice, text, note } => {
                Some((*choice, text.as_str(), note.as_str()))
            }
            _ => None,
        })
    }

    /// The approved text, once the round is approved.
    pub fn approved_text(&self) -> Option<&str> {
        match self.steps.last().map(|step| &step.step) {
            Some(FoldStep::Approve { text, .. }) => Some(text),
            _ => None,
        }
    }

    /// The note sent with a rejection.
    pub fn rejection(&self) -> Option<&str> {
        match self.steps.last().map(|step| &step.step) {
            Some(FoldStep::Reject { note }) => Some(note),
            _ => None,
        }
    }

    /// Records one step, if the round's stage allows it.
    pub fn apply(&mut self, at_ms: u64, step: FoldStep) -> Result<(), FoldError> {
        let stage = self.stage();
        let allowed = match (&step, stage) {
            (FoldStep::Ask { .. }, _) => false,
            (FoldStep::Answer { .. }, FoldStage::Asked | FoldStage::Folded) => self.kind.editable(),
            (FoldStep::Final { .. }, FoldStage::Answered) => true,
            (FoldStep::Approve { .. } | FoldStep::Reject { .. }, FoldStage::Asked) => true,
            (FoldStep::Approve { .. } | FoldStep::Reject { .. }, FoldStage::Folded) => true,
            // "Approve with my changes": the operator's own answer is final,
            // with no folding round. Only an editable round has an answer.
            (FoldStep::Approve { .. }, FoldStage::Answered) => self.kind.editable(),
            (FoldStep::Close, stage) => !stage.is_done(),
            _ => false,
        };
        if !allowed {
            return Err(FoldError::OutOfTurn {
                stage,
                step: step.name(),
            });
        }
        match &step {
            FoldStep::Answer { choice, text, note } => {
                if let Some(index) = choice {
                    if *index >= self.choices().len() {
                        return Err(FoldError::UnknownChoice(*index));
                    }
                }
                bounded("answer", text, MAX_FOLD_TEXT_BYTES)?;
                bounded("note", note, MAX_LABEL_BYTES)?;
            }
            FoldStep::Final { text } => {
                if text.trim().is_empty() {
                    return Err(FoldError::Empty("folded version"));
                }
                bounded("folded version", text, MAX_FOLD_TEXT_BYTES)?;
            }
            FoldStep::Approve { text, scope } => {
                if text != self.current_text() {
                    return Err(FoldError::NotShown);
                }
                let offered = self.scopes();
                let fits = match scope {
                    None => offered.is_empty(),
                    Some(scope) => offered.contains(scope),
                };
                if !fits {
                    return Err(FoldError::UnknownScope(*scope));
                }
            }
            FoldStep::Reject { note } => bounded("note", note, MAX_LABEL_BYTES)?,
            FoldStep::Ask { .. } | FoldStep::Close => {}
        }
        self.steps.push(TimedStep { at_ms, step });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices() -> Vec<String> {
        vec!["Approve".to_owned(), "Change it".to_owned()]
    }

    fn asking(kind: FoldKind, question: &str, choices: Vec<String>, example: &str) -> FoldAsk {
        FoldAsk {
            id: "fold-1".to_owned(),
            kind,
            host: "claude".to_owned(),
            session: "s1".to_owned(),
            question: question.to_owned(),
            choices,
            example: example.to_owned(),
            scopes: Vec::new(),
        }
    }

    fn question() -> FoldRound {
        FoldRound::ask(
            asking(
                FoldKind::Question,
                "Is this pattern right?",
                choices(),
                "Kinds are Rust.",
            ),
            10,
        )
        .expect("asks")
    }

    #[test]
    fn a_fold_runs_ask_answer_final_approve_and_keeps_every_step() {
        let mut round = question();
        assert_eq!(round.stage(), FoldStage::Asked);
        assert!(round.stage().operator_turn());
        round
            .apply(
                20,
                FoldStep::Answer {
                    choice: Some(1),
                    text: "Kinds are Rust, registered once.".to_owned(),
                    note: "say where".to_owned(),
                },
            )
            .expect("answer");
        assert_eq!(round.stage(), FoldStage::Answered);
        assert!(!round.stage().operator_turn());
        assert_eq!(
            round.last_answer(),
            Some((Some(1), "Kinds are Rust, registered once.", "say where"))
        );
        round
            .apply(
                30,
                FoldStep::Final {
                    text: "Kinds are Rust, registered once per kind.".to_owned(),
                },
            )
            .expect("final");
        assert_eq!(
            round.current_text(),
            "Kinds are Rust, registered once per kind."
        );
        round
            .apply(
                40,
                FoldStep::Approve {
                    text: "Kinds are Rust, registered once per kind.".to_owned(),
                    scope: None,
                },
            )
            .expect("approve");
        assert_eq!(round.stage(), FoldStage::Approved);
        assert_eq!(
            round.approved_text(),
            Some("Kinds are Rust, registered once per kind.")
        );
        assert_eq!(round.steps().len(), 4);
        assert!(round.apply(50, FoldStep::Close).is_err(), "done is done");
    }

    #[test]
    fn approve_as_is_and_edit_again_are_both_allowed() {
        let mut as_is = question();
        as_is
            .apply(
                20,
                FoldStep::Approve {
                    text: "Kinds are Rust.".to_owned(),
                    scope: None,
                },
            )
            .expect("approve the example as it stands");
        assert_eq!(as_is.approved_text(), Some("Kinds are Rust."));

        let mut again = question();
        let answer = FoldStep::Answer {
            choice: None,
            text: "v2".to_owned(),
            note: String::new(),
        };
        again.apply(20, answer.clone()).expect("answer");
        again
            .apply(
                30,
                FoldStep::Final {
                    text: "v3".to_owned(),
                },
            )
            .expect("final");
        again.apply(40, answer).expect("edit again");
        assert_eq!(again.stage(), FoldStage::Answered);
    }

    #[test]
    fn the_operator_can_approve_their_own_changes_at_once() {
        let mut round = question();
        round
            .apply(
                20,
                FoldStep::Answer {
                    choice: Some(1),
                    text: "Kinds are Rust, once each.".to_owned(),
                    note: "final".to_owned(),
                },
            )
            .expect("answer");
        assert_eq!(
            round.apply(
                21,
                FoldStep::Approve {
                    text: "Kinds are Rust.".to_owned(),
                    scope: None,
                }
            ),
            Err(FoldError::NotShown),
            "only the text the operator wrote"
        );
        round
            .apply(
                21,
                FoldStep::Approve {
                    text: "Kinds are Rust, once each.".to_owned(),
                    scope: None,
                },
            )
            .expect("approved with changes");
        assert_eq!(round.stage(), FoldStage::Approved);
        assert_eq!(round.approved_text(), Some("Kinds are Rust, once each."));
        assert_eq!(
            round.last_answer(),
            Some((Some(1), "Kinds are Rust, once each.", "final"))
        );
    }

    #[test]
    fn an_approval_must_name_the_text_the_operator_was_shown() {
        let mut round = question();
        assert_eq!(
            round.apply(
                20,
                FoldStep::Approve {
                    text: "something else".to_owned(),
                    scope: None,
                }
            ),
            Err(FoldError::NotShown)
        );
    }

    #[test]
    fn steps_out_of_turn_and_unknown_choices_are_refused() {
        let mut round = question();
        assert!(matches!(
            round.apply(
                20,
                FoldStep::Final {
                    text: "early".to_owned()
                }
            ),
            Err(FoldError::OutOfTurn { .. })
        ));
        assert_eq!(
            round.apply(
                20,
                FoldStep::Answer {
                    choice: Some(2),
                    text: String::new(),
                    note: String::new(),
                }
            ),
            Err(FoldError::UnknownChoice(2))
        );
        let ask_again = FoldStep::Ask {
            question: "q".to_owned(),
            choices: Vec::new(),
            example: String::new(),
            scopes: Vec::new(),
        };
        assert!(round.apply(20, ask_again).is_err());
    }

    #[test]
    fn a_permission_is_allowed_or_denied_as_it_stands() {
        let mut round = FoldRound::ask(
            asking(
                FoldKind::Permission,
                "Claude wants to run a command",
                vec!["Allow".to_owned(), "Deny".to_owned()],
                "git status",
            ),
            10,
        )
        .expect("asks");
        assert!(matches!(
            round.apply(
                20,
                FoldStep::Answer {
                    choice: None,
                    text: "rm -rf /".to_owned(),
                    note: String::new(),
                }
            ),
            Err(FoldError::OutOfTurn { .. })
        ));
        round
            .apply(
                20,
                FoldStep::Reject {
                    note: "not now".to_owned(),
                },
            )
            .expect("deny");
        assert_eq!(round.rejection(), Some("not now"));
    }

    #[test]
    fn an_allowance_takes_one_of_the_offered_scopes() {
        let mut ask = asking(
            FoldKind::Permission,
            "Codex wants to click Save",
            Vec::new(),
            "app.click: the Library's Save button",
        );
        ask.scopes = vec![Scope::Once, Scope::Session];
        let round = FoldRound::ask(ask, 10).expect("asks");
        assert_eq!(round.scopes(), [Scope::Once, Scope::Session]);
        let approve = |scope| FoldStep::Approve {
            text: "app.click: the Library's Save button".to_owned(),
            scope,
        };
        let mut none = round.clone();
        assert_eq!(
            none.apply(20, approve(None)),
            Err(FoldError::UnknownScope(None)),
            "a round that offers scopes needs one"
        );
        let mut always = round.clone();
        assert_eq!(
            always.apply(20, approve(Some(Scope::Always))),
            Err(FoldError::UnknownScope(Some(Scope::Always))),
            "only an offered scope"
        );
        let mut session = round;
        session
            .apply(20, approve(Some(Scope::Session)))
            .expect("an offered scope");
        assert_eq!(session.approved_scope(), Some(Scope::Session));

        let mut plain = question();
        assert_eq!(
            plain.apply(
                20,
                FoldStep::Approve {
                    text: "Kinds are Rust.".to_owned(),
                    scope: Some(Scope::Once),
                }
            ),
            Err(FoldError::UnknownScope(Some(Scope::Once))),
            "a plain question takes no scope"
        );
    }

    #[test]
    fn asking_checks_its_text() {
        let ask = |question: &str, choices: &[String], example: &str| {
            FoldRound::ask(
                asking(FoldKind::Question, question, choices.to_vec(), example),
                1,
            )
        };
        assert_eq!(ask(" ", &[], ""), Err(FoldError::Empty("question")));
        assert_eq!(
            ask("q", &[String::new()], ""),
            Err(FoldError::Empty("choice"))
        );
        let many = vec!["c".to_owned(); MAX_FOLD_CHOICES + 1];
        assert_eq!(
            ask("q", &many, ""),
            Err(FoldError::TooManyChoices(MAX_FOLD_CHOICES + 1))
        );
        let long = "x".repeat(MAX_FOLD_TEXT_BYTES + 1);
        assert!(matches!(
            ask("q", &[], &long),
            Err(FoldError::TooLong {
                field: "example",
                ..
            })
        ));
    }

    #[test]
    fn the_document_round_trips_and_refuses_newer_and_foreign_files() {
        let mut round = question();
        round
            .apply(
                20,
                FoldStep::Answer {
                    choice: Some(0),
                    text: "t".to_owned(),
                    note: String::new(),
                },
            )
            .expect("answer");
        let text = serde_json::to_string_pretty(&round).expect("serializes");
        assert!(text.contains("\"step\": \"answer\""), "{text}");
        assert!(text.contains("\"at_ms\": 20"), "{text}");
        assert_eq!(FoldRound::from_json(&text), Ok(round.clone()));

        assert!(text.contains("\"schema\": \"dpl.fold-round/1\""), "{text}");
        let newer = text.replacen(FOLD_ROUND_SCHEMA, "dpl.fold-round/2", 1);
        assert_eq!(FoldRound::from_json(&newer), Err(FoldError::Newer(2)));
        let foreign = text.replacen(FOLD_ROUND_SCHEMA, "dpl.other/1", 1);
        assert!(matches!(
            FoldRound::from_json(&foreign),
            Err(FoldError::WrongFormat(_))
        ));
        assert!(matches!(
            FoldRound::from_json("{\"schema\": \"dpl.fold-round/1\"}"),
            Err(FoldError::Parse(_))
        ));
    }
}

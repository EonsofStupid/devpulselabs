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

use crate::MAX_INTERACTION_TEXT_BYTES;

/// The document's schema version. A newer one is refused, never guessed at.
pub const FOLD_ROUND_V: u32 = 1;
pub const FOLD_ROUND_FORMAT: &str = "dpl.fold-round/1";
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
    /// The operator approves the text in front of them.
    Approve { text: String },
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
}

/// One round, as `.ai/fold/<id>.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoldRound {
    pub v: u32,
    pub format: String,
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
            Self::Newer(v) => write!(
                f,
                "this round is version {v}; this build reads version {FOLD_ROUND_V}"
            ),
            Self::WrongFormat(format) => write!(f, "`{format}` is not {FOLD_ROUND_FORMAT}"),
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
    bounded(field, text, MAX_INTERACTION_TEXT_BYTES)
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
            v: FOLD_ROUND_V,
            format: FOLD_ROUND_FORMAT.to_owned(),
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
                },
            }],
            used: false,
        })
    }

    /// Reads a round, refusing a newer version or another format.
    pub fn from_json(text: &str) -> Result<Self, FoldError> {
        #[derive(Deserialize)]
        struct Version {
            v: u32,
        }
        let version: Version =
            serde_json::from_str(text).map_err(|error| FoldError::Parse(error.to_string()))?;
        if version.v > FOLD_ROUND_V {
            return Err(FoldError::Newer(version.v));
        }
        let round: Self =
            serde_json::from_str(text).map_err(|error| FoldError::Parse(error.to_string()))?;
        if round.format != FOLD_ROUND_FORMAT {
            return Err(FoldError::WrongFormat(round.format));
        }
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
            Some(FoldStep::Approve { text }) => Some(text),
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
                bounded("note", note, MAX_INTERACTION_TEXT_BYTES)?;
            }
            FoldStep::Final { text } => {
                if text.trim().is_empty() {
                    return Err(FoldError::Empty("folded version"));
                }
                bounded("folded version", text, MAX_FOLD_TEXT_BYTES)?;
            }
            FoldStep::Approve { text } => {
                if text != self.current_text() {
                    return Err(FoldError::NotShown);
                }
            }
            FoldStep::Reject { note } => bounded("note", note, MAX_INTERACTION_TEXT_BYTES)?,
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
    fn an_approval_must_name_the_text_the_operator_was_shown() {
        let mut round = question();
        assert_eq!(
            round.apply(
                20,
                FoldStep::Approve {
                    text: "something else".to_owned()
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

        let newer = text.replacen("\"v\": 1", "\"v\": 2", 1);
        assert_eq!(FoldRound::from_json(&newer), Err(FoldError::Newer(2)));
        let foreign = text.replacen(FOLD_ROUND_FORMAT, "dpl.other/1", 1);
        assert!(matches!(
            FoldRound::from_json(&foreign),
            Err(FoldError::WrongFormat(_))
        ));
        assert!(matches!(
            FoldRound::from_json("{\"v\": 1}"),
            Err(FoldError::Parse(_))
        ));
    }
}

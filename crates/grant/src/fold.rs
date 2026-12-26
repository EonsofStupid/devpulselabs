//! The fold round (plan `ai-folder` §4.5): one question a coding AI puts to
//! the operator, kept as data with every step in order.
//!
//! The AI asks, with an example. The operator picks a choice, edits the
//! example and sends it, or approves it as it stands. The AI folds the edits
//! into one version, which the operator approves or edits again. A
//! permission round is the same card with a read-only example: the tool's
//! input, allowed or denied. A choices round asks one or more questions,
//! each with options to pick (one or several) and an "Other" answer; the
//! picks are the answer (plan `ai-folder` §4.5c).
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
/// The most questions one choices round asks.
pub const MAX_FOLD_QUESTIONS: usize = 8;
/// The most pictures one round shows (R326).
pub const MAX_FOLD_PICTURES: usize = 8;
/// The most notes one answer pins on its pictures (R326).
pub const MAX_PICTURE_NOTES: usize = 32;
/// The picture files a round shows, by their ending (R326): the formats
/// the workspace's `image` build reads.
pub const PICTURE_ENDINGS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// A numbered note the operator pinned on one of the round's pictures
/// (R326). Its place is kept as fractions of the picture, 0 to 1 across
/// and down, so zoom, pan and window size never move it; its number is its
/// place in the answer's list, from 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureNote {
    /// Which picture, by its place in the round's list.
    pub picture: usize,
    pub x: f32,
    pub y: f32,
    pub text: String,
}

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
    /// Questions with options: one pick or several per question, or an
    /// "Other" answer. The picks are the answer (Claude Code's
    /// `AskUserQuestion`, and any AI's multiple-choice `fold_ask`).
    Choices,
}

impl FoldKind {
    /// Whether the operator may edit the example and send it back.
    pub const fn editable(self) -> bool {
        matches!(self, Self::Question | Self::Requirement)
    }

    /// Whether the round takes an answer from the operator: every kind but
    /// a permission, which is only allowed or denied.
    pub const fn takes_answer(self) -> bool {
        !matches!(self, Self::Permission)
    }
}

/// One option a question offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub label: String,
    /// What picking it means, in a line or two.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// What it would look like (a mockup, a snippet), shown beside the
    /// question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// One question of a choices round.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceQuestion {
    /// A short tag for the question (`Top bar`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub header: String,
    pub question: String,
    pub options: Vec<ChoiceOption>,
    /// Several options may be picked.
    #[serde(default)]
    pub multiple: bool,
}

/// The operator's answer to one question: the options picked, by position,
/// and any "Other" text. A round's picks line up with its questions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoicePick {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<usize>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub other: String,
}

impl ChoicePick {
    /// Whether it answers its question at all.
    pub fn is_answered(&self) -> bool {
        !self.picked.is_empty() || !self.other.trim().is_empty()
    }
}

impl ChoiceQuestion {
    /// The answer as the asking AI reads it: the picked labels joined by
    /// ", ", then any "Other" text (Claude Code's `AskUserQuestion` takes
    /// exactly this shape).
    pub fn answer(&self, pick: &ChoicePick) -> String {
        let mut parts: Vec<&str> = pick
            .picked
            .iter()
            .filter_map(|index| self.options.get(*index))
            .map(|option| option.label.as_str())
            .collect();
        let other = pick.other.trim();
        if !other.is_empty() {
            parts.push(other);
        }
        parts.join(", ")
    }
}

/// The text a choices answer records: one line per question, its text and
/// the answer.
pub fn choices_text(questions: &[ChoiceQuestion], picks: &[ChoicePick]) -> String {
    questions
        .iter()
        .zip(picks)
        .map(|(question, pick)| format!("{}: {}", question.question, question.answer(pick)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// One step, in the order it happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
        /// A choices round's questions; empty for every other kind.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        questions: Vec<ChoiceQuestion>,
        /// The picture files shown beside the question (R326).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pictures: Vec<String>,
    },
    /// The operator answers: the choice picked, the example as edited, and
    /// a note; for a choices round, the picks, one per question.
    Answer {
        choice: Option<usize>,
        text: String,
        note: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        picks: Vec<ChoicePick>,
        /// The notes pinned on the round's pictures (R326).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<PictureNote>,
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
    Reject {
        note: String,
        /// The notes pinned on the round's pictures (R326).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<PictureNote>,
    },
    /// The window closed before a verdict.
    Close,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// A choices round's questions; empty for every other kind.
    pub questions: Vec<ChoiceQuestion>,
    /// The picture files to show beside the question (R326).
    pub pictures: Vec<String>,
}

/// One round, as `.ai/fold/<id>.json` holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    TooManyQuestions(usize),
    /// A choices round needs questions, and only a choices round has them.
    QuestionsNotKind,
    /// Question `n` (from 0) has neither a pick nor an "Other" answer.
    Unanswered(usize),
    /// Question `n` takes one pick and got several.
    OnePick(usize),
    /// Question `question` never offered option `option`.
    UnknownPick {
        question: usize,
        option: usize,
    },
    /// The picks do not line up with the questions.
    PicksMisfit {
        questions: usize,
        picks: usize,
    },
    /// The step is not one the round's stage allows.
    OutOfTurn {
        stage: FoldStage,
        step: &'static str,
    },
    /// An approval named text other than what the operator was shown.
    NotShown,
    /// An approval's scope was not one the round offered.
    UnknownScope(Option<Scope>),
    TooManyPictures(usize),
    /// A picture file whose ending is not one the card reads.
    NotAPicture(String),
    TooManyNotes(usize),
    /// A note on picture `n` (from 0), which the round never showed.
    UnknownPicture(usize),
    /// Note `n` (from 0) sits off its picture: outside 0 to 1, or not a
    /// number.
    OffPicture(usize),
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
            Self::TooManyQuestions(count) => {
                write!(f, "{count} questions; a card asks {MAX_FOLD_QUESTIONS}")
            }
            Self::QuestionsNotKind => {
                write!(
                    f,
                    "a choices round asks questions, and only a choices round does"
                )
            }
            Self::Unanswered(index) => write!(f, "question {} has no answer", index + 1),
            Self::OnePick(index) => write!(f, "question {} takes one pick", index + 1),
            Self::UnknownPick { question, option } => {
                write!(f, "question {} never offered option {option}", question + 1)
            }
            Self::PicksMisfit { questions, picks } => {
                write!(f, "{picks} answers for {questions} questions")
            }
            Self::OutOfTurn { stage, step } => {
                write!(f, "a round that is {stage:?} cannot take a `{step}` step")
            }
            Self::NotShown => write!(f, "the approval names text the operator was not shown"),
            Self::UnknownScope(scope) => write!(f, "the scope {scope:?} was not offered"),
            Self::TooManyPictures(count) => {
                write!(f, "{count} pictures; a card shows {MAX_FOLD_PICTURES}")
            }
            Self::NotAPicture(path) => write!(
                f,
                "`{path}` is not a picture the card reads: use {}",
                PICTURE_ENDINGS.join(", ")
            ),
            Self::TooManyNotes(count) => {
                write!(f, "{count} notes; an answer pins {MAX_PICTURE_NOTES}")
            }
            Self::UnknownPicture(index) => write!(f, "picture {} was never shown", index + 1),
            Self::OffPicture(index) => write!(f, "note {} is off its picture", index + 1),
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

/// A picture file the card can read, by its ending.
fn picture(path: &str) -> Result<(), FoldError> {
    label("picture", path)?;
    let ending = std::path::Path::new(path)
        .extension()
        .and_then(|ending| ending.to_str())
        .map(str::to_ascii_lowercase);
    if ending.is_some_and(|ending| PICTURE_ENDINGS.contains(&ending.as_str())) {
        Ok(())
    } else {
        Err(FoldError::NotAPicture(path.to_owned()))
    }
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
        if ask.pictures.len() > MAX_FOLD_PICTURES {
            return Err(FoldError::TooManyPictures(ask.pictures.len()));
        }
        for path in &ask.pictures {
            picture(path)?;
        }
        if (ask.kind == FoldKind::Choices) == ask.questions.is_empty() {
            return Err(FoldError::QuestionsNotKind);
        }
        if ask.questions.len() > MAX_FOLD_QUESTIONS {
            return Err(FoldError::TooManyQuestions(ask.questions.len()));
        }
        for question in &ask.questions {
            label("question", &question.question)?;
            bounded("header", &question.header, MAX_LABEL_BYTES)?;
            if question.options.is_empty() {
                return Err(FoldError::Empty("options"));
            }
            if question.options.len() > MAX_FOLD_CHOICES {
                return Err(FoldError::TooManyChoices(question.options.len()));
            }
            for option in &question.options {
                label("option", &option.label)?;
                bounded("description", &option.description, MAX_LABEL_BYTES)?;
                if let Some(preview) = &option.preview {
                    bounded("preview", preview, MAX_FOLD_TEXT_BYTES)?;
                }
            }
        }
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
                    questions: ask.questions,
                    pictures: ask.pictures,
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

    /// A choices round's questions.
    pub fn questions(&self) -> &[ChoiceQuestion] {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { questions, .. }) => questions,
            _ => &[],
        }
    }

    /// The picture files shown beside the question (R326).
    pub fn pictures(&self) -> &[String] {
        match self.steps.first().map(|step| &step.step) {
            Some(FoldStep::Ask { pictures, .. }) => pictures,
            _ => &[],
        }
    }

    /// The notes the operator pinned with their newest answer or their
    /// rejection (R326).
    pub fn notes(&self) -> &[PictureNote] {
        self.steps
            .iter()
            .rev()
            .find_map(|step| match &step.step {
                FoldStep::Answer { notes, .. } | FoldStep::Reject { notes, .. } => {
                    Some(notes.as_slice())
                }
                _ => None,
            })
            .unwrap_or_default()
    }

    /// The newest picks the operator sent, one per question.
    pub fn picks(&self) -> &[ChoicePick] {
        self.steps
            .iter()
            .rev()
            .find_map(|step| match &step.step {
                FoldStep::Answer { picks, .. } => Some(picks.as_slice()),
                _ => None,
            })
            .unwrap_or_default()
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
            FoldStep::Answer {
                choice, text, note, ..
            } => Some((*choice, text.as_str(), note.as_str())),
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
            Some(FoldStep::Reject { note, .. }) => Some(note),
            _ => None,
        }
    }

    /// Picks fit a choices round exactly: one per question, each answered,
    /// one pick where only one is taken, every pick offered. Any other round
    /// takes none.
    fn check_picks(&self, picks: &[ChoicePick]) -> Result<(), FoldError> {
        let questions = self.questions();
        if picks.len() != questions.len() {
            return Err(FoldError::PicksMisfit {
                questions: questions.len(),
                picks: picks.len(),
            });
        }
        for (index, (question, pick)) in questions.iter().zip(picks).enumerate() {
            if !pick.is_answered() {
                return Err(FoldError::Unanswered(index));
            }
            if !question.multiple && pick.picked.len() > 1 {
                return Err(FoldError::OnePick(index));
            }
            if let Some(option) = pick
                .picked
                .iter()
                .find(|option| **option >= question.options.len())
            {
                return Err(FoldError::UnknownPick {
                    question: index,
                    option: *option,
                });
            }
            bounded("other", &pick.other, MAX_LABEL_BYTES)?;
        }
        Ok(())
    }

    /// Notes fit the round's pictures: each on a picture it showed, on the
    /// picture, with words within the label bound.
    fn check_notes(&self, notes: &[PictureNote]) -> Result<(), FoldError> {
        if notes.len() > MAX_PICTURE_NOTES {
            return Err(FoldError::TooManyNotes(notes.len()));
        }
        let shown = self.pictures().len();
        let on = |at: f32| at.is_finite() && (0.0..=1.0).contains(&at);
        for (index, note) in notes.iter().enumerate() {
            if note.picture >= shown {
                return Err(FoldError::UnknownPicture(note.picture));
            }
            if !on(note.x) || !on(note.y) {
                return Err(FoldError::OffPicture(index));
            }
            bounded("note", &note.text, MAX_LABEL_BYTES)?;
        }
        Ok(())
    }

    /// Records one step, if the round's stage allows it.
    pub fn apply(&mut self, at_ms: u64, step: FoldStep) -> Result<(), FoldError> {
        let stage = self.stage();
        let allowed = match (&step, stage) {
            (FoldStep::Ask { .. }, _) => false,
            (FoldStep::Answer { .. }, FoldStage::Asked | FoldStage::Folded) => {
                self.kind.takes_answer()
            }
            (FoldStep::Final { .. }, FoldStage::Answered) => true,
            (FoldStep::Approve { .. } | FoldStep::Reject { .. }, FoldStage::Asked) => true,
            (FoldStep::Approve { .. } | FoldStep::Reject { .. }, FoldStage::Folded) => true,
            // "Approve with my changes": the operator's own answer is final,
            // with no folding round. Only an editable round has an answer.
            (FoldStep::Approve { .. }, FoldStage::Answered) => self.kind.takes_answer(),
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
            FoldStep::Answer {
                choice,
                text,
                note,
                picks,
                notes,
            } => {
                if let Some(index) = choice {
                    if *index >= self.choices().len() {
                        return Err(FoldError::UnknownChoice(*index));
                    }
                }
                bounded("answer", text, MAX_FOLD_TEXT_BYTES)?;
                bounded("note", note, MAX_LABEL_BYTES)?;
                self.check_picks(picks)?;
                self.check_notes(notes)?;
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
            FoldStep::Reject { note, notes } => {
                bounded("note", note, MAX_LABEL_BYTES)?;
                self.check_notes(notes)?;
            }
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
            pictures: Vec::new(),
            id: "fold-1".to_owned(),
            kind,
            host: "claude".to_owned(),
            session: "s1".to_owned(),
            question: question.to_owned(),
            choices,
            example: example.to_owned(),
            scopes: Vec::new(),
            questions: Vec::new(),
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
                    notes: Vec::new(),
                    choice: Some(1),
                    text: "Kinds are Rust, registered once.".to_owned(),
                    note: "say where".to_owned(),
                    picks: Vec::new(),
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
            notes: Vec::new(),
            choice: None,
            text: "v2".to_owned(),
            note: String::new(),
            picks: Vec::new(),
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
                    notes: Vec::new(),
                    choice: Some(1),
                    text: "Kinds are Rust, once each.".to_owned(),
                    note: "final".to_owned(),
                    picks: Vec::new(),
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
                    notes: Vec::new(),
                    choice: Some(2),
                    text: String::new(),
                    note: String::new(),
                    picks: Vec::new(),
                }
            ),
            Err(FoldError::UnknownChoice(2))
        );
        let ask_again = FoldStep::Ask {
            pictures: Vec::new(),
            question: "q".to_owned(),
            choices: Vec::new(),
            example: String::new(),
            scopes: Vec::new(),
            questions: Vec::new(),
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
                    notes: Vec::new(),
                    choice: None,
                    text: "rm -rf /".to_owned(),
                    note: String::new(),
                    picks: Vec::new(),
                }
            ),
            Err(FoldError::OutOfTurn { .. })
        ));
        round
            .apply(
                20,
                FoldStep::Reject {
                    notes: Vec::new(),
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
                    notes: Vec::new(),
                    choice: Some(0),
                    text: "t".to_owned(),
                    note: String::new(),
                    picks: Vec::new(),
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

    fn choices_ask() -> FoldAsk {
        let option = |label: &str, preview: Option<&str>| ChoiceOption {
            label: label.to_owned(),
            description: format!("{label}, described"),
            preview: preview.map(str::to_owned),
        };
        FoldAsk {
            pictures: Vec::new(),
            id: "choices-1".to_owned(),
            kind: FoldKind::Choices,
            host: "claude".to_owned(),
            session: "s1".to_owned(),
            question: "Claude asks".to_owned(),
            choices: Vec::new(),
            example: String::new(),
            scopes: Vec::new(),
            questions: vec![
                ChoiceQuestion {
                    header: "Top bar".to_owned(),
                    question: "What does the top bar show?".to_owned(),
                    options: vec![
                        option("The chat's title", Some("| Choice poll |")),
                        option("The AI's name", None),
                    ],
                    multiple: false,
                },
                ChoiceQuestion {
                    header: "Measure".to_owned(),
                    question: "What should be measured?".to_owned(),
                    options: vec![
                        option("Tokens", None),
                        option("Time", None),
                        option("Files", None),
                    ],
                    multiple: true,
                },
            ],
        }
    }

    fn picks(first: &[usize], second: &[usize], other: &str) -> Vec<ChoicePick> {
        vec![
            ChoicePick {
                picked: first.to_vec(),
                other: String::new(),
            },
            ChoicePick {
                picked: second.to_vec(),
                other: other.to_owned(),
            },
        ]
    }

    fn answer(picks: Vec<ChoicePick>, text: &str) -> FoldStep {
        FoldStep::Answer {
            notes: Vec::new(),
            choice: None,
            text: text.to_owned(),
            note: String::new(),
            picks,
        }
    }

    /// A choices round: one pick for the one-pick question, several for the
    /// other, and "Other" text; the answer is approved as it stands.
    #[test]
    fn a_choices_round_takes_its_picks_and_approves_them() {
        let ask = choices_ask();
        let questions = ask.questions.clone();
        let mut round = FoldRound::ask(ask, 1).expect("asks");
        assert_eq!(round.questions().len(), 2);
        let chosen = picks(&[0], &[0, 2], "cost too");
        let text = choices_text(&questions, &chosen);
        assert_eq!(
            text,
            "What does the top bar show?: The chat's title\nWhat should be measured?: Tokens, Files, cost too"
        );
        round
            .apply(2, answer(chosen.clone(), &text))
            .expect("answers");
        round
            .apply(
                3,
                FoldStep::Approve {
                    text: text.clone(),
                    scope: None,
                },
            )
            .expect("approves");
        assert_eq!(round.stage(), FoldStage::Approved);
        assert_eq!(round.picks(), chosen.as_slice());
        let back = FoldRound::from_json(&serde_json::to_string(&round).unwrap()).unwrap();
        assert_eq!(back, round, "the picks survive the file");
    }

    #[test]
    fn picks_that_do_not_fit_the_questions_are_refused() {
        let round = FoldRound::ask(choices_ask(), 1).expect("asks");
        let refused = |chosen: Vec<ChoicePick>| {
            let mut round = round.clone();
            round.apply(2, answer(chosen, "x")).expect_err("refused")
        };
        assert_eq!(refused(picks(&[], &[1], "")), FoldError::Unanswered(0));
        assert_eq!(refused(picks(&[0, 1], &[1], "")), FoldError::OnePick(0));
        assert_eq!(
            refused(picks(&[0], &[7], "")),
            FoldError::UnknownPick {
                question: 1,
                option: 7
            }
        );
        assert_eq!(
            refused(vec![ChoicePick::default()]),
            FoldError::PicksMisfit {
                questions: 2,
                picks: 1
            }
        );
        // "Other" alone answers a question.
        let mut ok = round.clone();
        ok.apply(2, answer(picks(&[1], &[], "something else"), "x"))
            .expect("other text is an answer");
    }

    #[test]
    fn only_a_choices_round_has_questions() {
        let mut no_questions = choices_ask();
        no_questions.questions.clear();
        assert_eq!(
            FoldRound::ask(no_questions, 1).unwrap_err(),
            FoldError::QuestionsNotKind
        );
        let mut stray = choices_ask();
        stray.kind = FoldKind::Question;
        assert_eq!(
            FoldRound::ask(stray, 1).unwrap_err(),
            FoldError::QuestionsNotKind
        );
        let mut round = question();
        assert_eq!(
            round
                .apply(2, answer(picks(&[0], &[0], ""), "x"))
                .unwrap_err(),
            FoldError::PicksMisfit {
                questions: 0,
                picks: 2
            },
            "a plain question takes no picks"
        );
    }

    fn with_pictures(pictures: &[&str]) -> Result<FoldRound, FoldError> {
        let mut ask = asking(FoldKind::Question, "Is this layout right?", Vec::new(), "");
        ask.pictures = pictures.iter().map(|&path| path.to_owned()).collect();
        FoldRound::ask(ask, 1)
    }

    fn note(picture: usize, x: f32, y: f32, text: &str) -> PictureNote {
        PictureNote {
            picture,
            x,
            y,
            text: text.to_owned(),
        }
    }

    fn answer_with(notes: Vec<PictureNote>) -> FoldStep {
        FoldStep::Answer {
            choice: None,
            text: String::new(),
            note: String::new(),
            picks: Vec::new(),
            notes,
        }
    }

    /// R326: a round shows only pictures the card reads, and no more than
    /// a card holds.
    #[test]
    fn a_round_shows_only_pictures_the_card_reads() {
        let round = with_pictures(&["D:/shots/reference.PNG", "D:/shots/b.webp"]).expect("asks");
        assert_eq!(round.pictures().len(), 2);
        assert_eq!(
            with_pictures(&["D:/shots/notes.txt"]).err(),
            Some(FoldError::NotAPicture("D:/shots/notes.txt".to_owned()))
        );
        assert_eq!(
            with_pictures(&["   "]).err(),
            Some(FoldError::Empty("picture"))
        );
        let many = vec!["D:/a.png"; MAX_FOLD_PICTURES + 1];
        assert_eq!(
            with_pictures(&many).err(),
            Some(FoldError::TooManyPictures(MAX_FOLD_PICTURES + 1))
        );
    }

    /// R326: notes ride with the answer and with a rejection, each on a
    /// picture the round showed and on the picture.
    #[test]
    fn notes_sit_on_the_rounds_pictures() {
        let mut round = with_pictures(&["D:/shots/reference.png"]).expect("asks");
        let off = answer_with(vec![note(0, 1.2, 0.5, "off")]);
        assert_eq!(round.apply(2, off), Err(FoldError::OffPicture(0)));
        let nan = answer_with(vec![note(0, f32::NAN, 0.5, "nan")]);
        assert_eq!(round.apply(2, nan), Err(FoldError::OffPicture(0)));
        let elsewhere = answer_with(vec![note(1, 0.5, 0.5, "where?")]);
        assert_eq!(round.apply(2, elsewhere), Err(FoldError::UnknownPicture(1)));
        let crowd = answer_with(vec![note(0, 0.5, 0.5, ""); MAX_PICTURE_NOTES + 1]);
        assert_eq!(
            round.apply(2, crowd),
            Err(FoldError::TooManyNotes(MAX_PICTURE_NOTES + 1))
        );
        let good = vec![note(0, 0.25, 0.75, "the gutter is too wide")];
        round.apply(2, answer_with(good.clone())).expect("answers");
        assert_eq!(round.notes(), good.as_slice());

        let mut declined = with_pictures(&["D:/shots/reference.png"]).expect("asks");
        declined
            .apply(
                2,
                FoldStep::Reject {
                    note: "not yet".to_owned(),
                    notes: good.clone(),
                },
            )
            .expect("declines");
        assert_eq!(declined.notes(), good.as_slice());
        assert_eq!(declined.rejection(), Some("not yet"));

        let mut plain = question();
        let stray = answer_with(vec![note(0, 0.5, 0.5, "no pictures here")]);
        assert_eq!(plain.apply(2, stray), Err(FoldError::UnknownPicture(0)));
    }

    /// A round written before R326 has no pictures and no notes, and reads
    /// the same; one with them round-trips.
    #[test]
    fn pictures_and_notes_round_trip_and_older_rounds_still_read() {
        let older = serde_json::to_string(&question()).expect("writes");
        assert!(!older.contains("pictures") && !older.contains("notes"));
        assert!(FoldRound::from_json(&older)
            .expect("reads")
            .pictures()
            .is_empty());

        let mut round = with_pictures(&["D:/shots/reference.png"]).expect("asks");
        round
            .apply(2, answer_with(vec![note(0, 0.5, 0.25, "here")]))
            .expect("answers");
        let text = serde_json::to_string(&round).expect("writes");
        assert_eq!(FoldRound::from_json(&text).expect("reads"), round);
    }
}

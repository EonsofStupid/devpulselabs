//! Interactions — behaviour as data (R323 part 5, `docs/design/design-system.md` §3).
//!
//! When a block sends an [`Event`] (it was tapped, its video ended), the
//! slide runs that source's chain: ordered [`Step`]s, each an [`Action`] (a
//! typed command), an optional effect from the motion pool, and a wait after
//! the step before it. The industry's words: triggers and actions
//! (Storyline, PowerPoint, Figma), and the Command pattern for actions.
//!
//! The [`ACTIONS`] and [`EVENTS`] tables are the catalog: which blocks send
//! which events and take which actions, and the words the editor shows. The
//! validator, the editor's menus and the Workbench shelf all read them.
//!
//! A block's starting state is derived, never stored: a block some `show`
//! targets waits hidden ([`starts_hidden`]); a block some `open` targets
//! lives only in the pop-up ([`popup_only`]).

use crate::{Block, Issue, Slide};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Event {
    /// A tap (or a click) on the block.
    Tap,
    /// The block's video played to its end.
    Ended,
}

/// What to do: one typed command. A command with a target names a block of
/// the same slide by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Action {
    Next,
    Back,
    Close,
    Play { target: String },
    Pause { target: String },
    Show { target: String },
    Hide { target: String },
    Open { target: String },
    Pulse { target: String },
}

/// An action without its target: what the catalog and the editor's chips
/// talk about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ActionKind {
    Next,
    Back,
    Close,
    Play,
    Pause,
    Show,
    Hide,
    Open,
    Pulse,
}

impl Action {
    pub fn kind(&self) -> ActionKind {
        match self {
            Action::Next => ActionKind::Next,
            Action::Back => ActionKind::Back,
            Action::Close => ActionKind::Close,
            Action::Play { .. } => ActionKind::Play,
            Action::Pause { .. } => ActionKind::Pause,
            Action::Show { .. } => ActionKind::Show,
            Action::Hide { .. } => ActionKind::Hide,
            Action::Open { .. } => ActionKind::Open,
            Action::Pulse { .. } => ActionKind::Pulse,
        }
    }

    /// The block this action works on, when it has one.
    pub fn target(&self) -> Option<&str> {
        match self {
            Action::Next | Action::Back | Action::Close => None,
            Action::Play { target }
            | Action::Pause { target }
            | Action::Show { target }
            | Action::Hide { target }
            | Action::Open { target }
            | Action::Pulse { target } => Some(target),
        }
    }
}

impl ActionKind {
    /// This kind as an action on `target` (ignored by the kinds that take
    /// none).
    pub fn on(self, target: &str) -> Action {
        let target = target.to_owned();
        match self {
            ActionKind::Next => Action::Next,
            ActionKind::Back => Action::Back,
            ActionKind::Close => Action::Close,
            ActionKind::Play => Action::Play { target },
            ActionKind::Pause => Action::Pause { target },
            ActionKind::Show => Action::Show { target },
            ActionKind::Hide => Action::Hide { target },
            ActionKind::Open => Action::Open { target },
            ActionKind::Pulse => Action::Pulse { target },
        }
    }

    /// This kind's row of the catalog.
    pub fn spec(self) -> &'static ActionSpec {
        ACTIONS
            .iter()
            .find(|spec| spec.kind == self)
            .expect("every action kind has a catalog row (tested)")
    }
}

/// One link of a chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub action: Action,
    /// A motion-pool effect id (`reward-pulse`); absent takes the action's
    /// own ([`ActionSpec::effect`]). Only an action that moves something
    /// takes one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    /// How long after the step before it this one runs, in milliseconds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wait_ms: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Step {
    /// `action`, with its own effect and no wait.
    pub fn of(action: Action) -> Self {
        Self {
            action,
            effect: None,
            wait_ms: 0,
        }
    }

    /// The effect this step moves by: its own, else its action's, else none.
    pub fn effect_id(&self) -> Option<&str> {
        self.effect.as_deref().or(self.action.kind().spec().effect)
    }
}

/// The wiring: when `source` sends `when`, run `run`, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub when: Event,
    /// The block that sends the event, by its id.
    pub source: String,
    pub run: Vec<Step>,
}

/// Who may be a target, or a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// No block: the action works on the slide or the show.
    Nothing,
    /// Any block of the slide.
    AnyBlock,
    /// Only a video.
    Video,
}

impl Reach {
    /// Whether `block` is in reach.
    pub fn admits(self, block: &Block) -> bool {
        match self {
            Reach::Nothing => false,
            Reach::AnyBlock => true,
            Reach::Video => is_video(block),
        }
    }
}

/// One row of the action catalog.
#[derive(Debug)]
pub struct ActionSpec {
    pub kind: ActionKind,
    /// The id the JSON says (`"do": "open"`).
    pub id: &'static str,
    /// What the editor's chip says.
    pub label: &'static str,
    /// The chip's tooltip.
    pub tip: &'static str,
    pub target: Reach,
    /// The effect it moves by when a step names none; `None` for an action
    /// that moves nothing (it takes no effect at all).
    pub effect: Option<&'static str>,
    /// The effects the editor offers for it, as (motion-pool id, what the
    /// chip says), its own first. A step may name any pool effect.
    pub effects: &'static [(&'static str, &'static str)],
}

impl ActionSpec {
    /// Whether a step of this action may carry an effect.
    pub fn moves(&self) -> bool {
        self.effect.is_some()
    }
}

/// Every action, in the order the editor offers them.
pub const ACTIONS: [ActionSpec; 9] = [
    ActionSpec {
        kind: ActionKind::Open,
        id: "open",
        label: "Open as a pop-up",
        tip: "Open a line, picture or video over the card, as a pop-up; a tap outside it closes it",
        target: Reach::AnyBlock,
        effect: Some("enter-bloom"),
        effects: &[
            ("enter-bloom", "Bloom"),
            ("reveal-pop", "Pop"),
            ("enter-rise", "Rise"),
            ("enter-fade", "Fade"),
            ("flip-fade", "Flip"),
        ],
    },
    ActionSpec {
        kind: ActionKind::Play,
        id: "play",
        label: "Play",
        tip: "Play a video on this card from where it stopped",
        target: Reach::Video,
        effect: None,
        effects: &[],
    },
    ActionSpec {
        kind: ActionKind::Pause,
        id: "pause",
        label: "Pause",
        tip: "Pause a video on this card where it is",
        target: Reach::Video,
        effect: None,
        effects: &[],
    },
    ActionSpec {
        kind: ActionKind::Show,
        id: "show",
        label: "Show",
        tip: "Show a line or picture that waits hidden until now",
        target: Reach::AnyBlock,
        effect: Some("reveal-pop"),
        effects: &[
            ("reveal-pop", "Pop"),
            ("enter-bloom", "Bloom"),
            ("enter-rise", "Rise"),
            ("enter-fade", "Fade"),
            ("flip-fade", "Flip"),
        ],
    },
    ActionSpec {
        kind: ActionKind::Hide,
        id: "hide",
        label: "Hide",
        tip: "Hide a line or picture",
        target: Reach::AnyBlock,
        effect: Some("enter-fade"),
        effects: &[("enter-fade", "Fade")],
    },
    ActionSpec {
        kind: ActionKind::Pulse,
        id: "pulse",
        label: "Pulse",
        tip: "Make a line or picture pulse once, to draw the eye",
        target: Reach::AnyBlock,
        effect: Some("reward-pulse"),
        effects: &[
            ("reward-pulse", "Pulse once"),
            ("hotspot-pulse", "Keep pulsing"),
        ],
    },
    ActionSpec {
        kind: ActionKind::Close,
        id: "close",
        label: "Close the pop-up",
        tip: "Close the pop-up that is open, if one is",
        target: Reach::Nothing,
        effect: None,
        effects: &[],
    },
    ActionSpec {
        kind: ActionKind::Next,
        id: "next",
        label: "Next",
        tip: "Go on to the next tap of the show, as a tap on the screen does",
        target: Reach::Nothing,
        effect: None,
        effects: &[],
    },
    ActionSpec {
        kind: ActionKind::Back,
        id: "back",
        label: "Back",
        tip: "Go back one tap of the show",
        target: Reach::Nothing,
        effect: None,
        effects: &[],
    },
];

/// One row of the event catalog.
#[derive(Debug)]
pub struct EventSpec {
    pub event: Event,
    pub id: &'static str,
    /// What the editor says ("When it's tapped").
    pub label: &'static str,
    pub tip: &'static str,
    /// Which blocks send it.
    pub source: Reach,
}

/// Every event.
pub const EVENTS: [EventSpec; 2] = [
    EventSpec {
        event: Event::Tap,
        id: "tap",
        label: "When it's tapped",
        tip: "Runs when someone taps (or clicks) this line or picture during the show",
        source: Reach::AnyBlock,
    },
    EventSpec {
        event: Event::Ended,
        id: "ended",
        label: "When the video ends",
        tip: "Runs when this video has played to its end",
        source: Reach::Video,
    },
];

impl Event {
    /// This event's row of the catalog.
    pub fn spec(self) -> &'static EventSpec {
        EVENTS
            .iter()
            .find(|spec| spec.event == self)
            .expect("every event has a catalog row (tested)")
    }
}

/// Whether `block` is a video.
pub fn is_video(block: &Block) -> bool {
    matches!(block, Block::Media { show, .. } if show == "video")
}

/// The events `block` sends, in catalog order.
pub fn events_of(block: &Block) -> impl Iterator<Item = Event> + '_ {
    EVENTS
        .iter()
        .filter(move |spec| spec.source.admits(block))
        .map(|spec| spec.event)
}

/// Every block a step of `slide` targets with `kind`.
fn targets_of(slide: &Slide, kind: ActionKind) -> BTreeSet<&str> {
    slide
        .interactions
        .iter()
        .flat_map(|i| &i.run)
        .filter(|step| step.action.kind() == kind)
        .filter_map(|step| step.action.target())
        .collect()
}

/// The blocks that wait hidden when the slide arrives: every block a `show`
/// targets.
pub fn starts_hidden(slide: &Slide) -> BTreeSet<&str> {
    targets_of(slide, ActionKind::Show)
}

/// The blocks that live only in the pop-up, never painted on the stage:
/// every block an `open` targets.
pub fn popup_only(slide: &Slide) -> BTreeSet<&str> {
    targets_of(slide, ActionKind::Open)
}

impl Slide {
    /// The chain `source` runs on `when`, if it has one.
    pub fn chain(&self, when: Event, source: &str) -> Option<&[Step]> {
        self.interactions
            .iter()
            .find(|i| i.when == when && i.source == source)
            .map(|i| i.run.as_slice())
    }

    /// Set the chain `source` runs on `when`; an empty chain removes it.
    pub fn set_chain(&mut self, when: Event, source: &str, run: Vec<Step>) {
        let at = self
            .interactions
            .iter()
            .position(|i| i.when == when && i.source == source);
        match (at, run.is_empty()) {
            (Some(at), true) => {
                self.interactions.remove(at);
            }
            (Some(at), false) => self.interactions[at].run = run,
            (None, true) => {}
            (None, false) => self.interactions.push(Interaction {
                when,
                source: source.to_owned(),
                run,
            }),
        }
    }
}

/// The interaction checks of [`crate::validate`]: sources, targets, events
/// and effects against the catalog and the slide's blocks.
pub(crate) fn validate(slide: &Slide, issues: &mut Vec<Issue>) {
    let block = |id: &str| slide.blocks.iter().find(|b| b.id() == id);
    let mut seen = BTreeSet::new();
    for (n, interaction) in slide.interactions.iter().enumerate() {
        let at = format!("interactions.{n}");
        let mut push = |message: String| {
            issues.push(Issue {
                path: at.clone(),
                message,
            })
        };
        if !seen.insert((interaction.when, interaction.source.as_str())) {
            push(format!(
                "{:?} already has a chain for {}",
                interaction.source,
                interaction.when.spec().id
            ));
        }
        match block(&interaction.source) {
            None => push(format!("source {:?} is not a block", interaction.source)),
            Some(source) if !interaction.when.spec().source.admits(source) => push(format!(
                "{:?} never sends {}",
                interaction.source,
                interaction.when.spec().id
            )),
            Some(_) => {}
        }
        if interaction.run.is_empty() {
            push("a chain needs at least one step".into());
        }
        for step in &interaction.run {
            let spec = step.action.kind().spec();
            if let Some(target) = step.action.target() {
                match block(target) {
                    None => push(format!("{} targets {target:?}, not a block", spec.id)),
                    Some(b) if !spec.target.admits(b) => {
                        push(format!("{} cannot reach {target:?}", spec.id))
                    }
                    Some(_) => {}
                }
            }
            if let Some(effect) = &step.effect {
                if !spec.moves() {
                    push(format!("{} moves nothing, so it takes no effect", spec.id));
                } else if dpl_coldlight::motion::effect(effect).is_none() {
                    push(format!("unknown effect {effect:?}"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(id: &str) -> Block {
        Block::Text {
            id: id.into(),
            preset: None,
            tone: None,
            text: id.into(),
            font: None,
            size: None,
            ink: None,
            enter: None,
            unlinked_from: None,
        }
    }

    fn media(id: &str, show: &str) -> Block {
        Block::Media {
            id: id.into(),
            preset: None,
            tone: None,
            show: show.into(),
            src: format!("media/{id}.mp4"),
            fit: None,
            poster: None,
            enter: None,
            unlinked_from: None,
        }
    }

    fn slide() -> Slide {
        let mut slide = Slide::new("media@1");
        slide.blocks = vec![text("watch"), text("note"), media("demo", "video")];
        slide
    }

    fn issues(slide: &Slide) -> Vec<String> {
        let mut found = Vec::new();
        validate(slide, &mut found);
        found.into_iter().map(|i| i.message).collect()
    }

    #[test]
    fn the_catalog_covers_every_kind_and_event_once() {
        for kind in [
            ActionKind::Next,
            ActionKind::Back,
            ActionKind::Close,
            ActionKind::Play,
            ActionKind::Pause,
            ActionKind::Show,
            ActionKind::Hide,
            ActionKind::Open,
            ActionKind::Pulse,
        ] {
            assert_eq!(ACTIONS.iter().filter(|s| s.kind == kind).count(), 1);
            let action = kind.on("demo");
            assert_eq!(action.kind(), kind);
            assert_eq!(
                action.target().is_some(),
                kind.spec().target != Reach::Nothing
            );
            let json = serde_json::to_value(&action).unwrap();
            assert_eq!(json["do"], kind.spec().id, "the JSON says the catalog's id");
        }
        for event in [Event::Tap, Event::Ended] {
            assert_eq!(EVENTS.iter().filter(|s| s.event == event).count(), 1);
            let json = serde_json::to_value(event).unwrap();
            assert_eq!(json, event.spec().id);
        }
        // Every default and offered effect is in the motion pool, and an
        // action offers effects exactly when it moves something, its own
        // first.
        for spec in &ACTIONS {
            if let Some(effect) = spec.effect {
                assert!(dpl_coldlight::motion::effect(effect).is_some(), "{effect}");
            }
            for (effect, _) in spec.effects {
                assert!(dpl_coldlight::motion::effect(effect).is_some(), "{effect}");
            }
            assert_eq!(spec.moves(), !spec.effects.is_empty(), "{}", spec.id);
            assert_eq!(
                spec.effects.first().map(|(id, _)| *id),
                spec.effect,
                "{}",
                spec.id
            );
        }
    }

    #[test]
    fn a_chain_reads_and_writes_as_the_plan_shows() {
        let json = r#"{ "when": "tap", "source": "watch", "run": [
            { "action": { "do": "pulse", "target": "watch" }, "effect": "reward-pulse" },
            { "action": { "do": "open", "target": "demo" }, "wait_ms": 300 } ] }"#;
        let interaction: Interaction = serde_json::from_str(json).unwrap();
        assert_eq!(interaction.when, Event::Tap);
        assert_eq!(interaction.run.len(), 2);
        assert_eq!(interaction.run[1].wait_ms, 300);
        assert_eq!(interaction.run[1].effect_id(), Some("enter-bloom"));
        let back = serde_json::to_value(&interaction).unwrap();
        assert!(
            back["run"][1].get("effect").is_none(),
            "absent stays absent"
        );
        assert!(
            back["run"][0].get("wait_ms").is_none(),
            "no wait is not written"
        );
    }

    #[test]
    fn a_misspelt_action_or_field_fails_at_load() {
        for bad in [
            r#"{ "do": "opne", "target": "demo" }"#,
            r#"{ "do": "open", "target": "demo", "speed": 2 }"#,
            r#"{ "do": "open" }"#,
        ] {
            assert!(serde_json::from_str::<Action>(bad).is_err(), "{bad}");
        }
        let extra = r#"{ "action": { "do": "next" }, "delay": 3 }"#;
        assert!(serde_json::from_str::<Step>(extra).is_err());
    }

    #[test]
    fn the_validator_checks_sources_targets_events_and_effects() {
        let mut ok = slide();
        ok.set_chain(
            Event::Tap,
            "watch",
            vec![
                Step::of(Action::Pulse {
                    target: "watch".into(),
                }),
                Step::of(Action::Open {
                    target: "demo".into(),
                }),
            ],
        );
        ok.set_chain(Event::Ended, "demo", vec![Step::of(Action::Close)]);
        assert!(issues(&ok).is_empty(), "{:?}", issues(&ok));

        let mut bad = slide();
        bad.interactions = vec![
            Interaction {
                when: Event::Tap,
                source: "ghost".into(),
                run: vec![],
            },
            Interaction {
                when: Event::Ended,
                source: "note".into(),
                run: vec![Step::of(Action::Play {
                    target: "note".into(),
                })],
            },
            Interaction {
                when: Event::Tap,
                source: "watch".into(),
                run: vec![
                    Step {
                        action: Action::Next,
                        effect: Some("reward-pulse".into()),
                        wait_ms: 0,
                    },
                    Step {
                        action: Action::Show {
                            target: "nowhere".into(),
                        },
                        effect: Some("no-such-effect".into()),
                        wait_ms: 0,
                    },
                ],
            },
            Interaction {
                when: Event::Tap,
                source: "watch".into(),
                run: vec![Step::of(Action::Back)],
            },
        ];
        let all = issues(&bad).join(" | ");
        for expected in [
            "source \"ghost\" is not a block",
            "at least one step",
            "\"note\" never sends ended",
            "play cannot reach \"note\"",
            "next moves nothing",
            "show targets \"nowhere\"",
            "unknown effect \"no-such-effect\"",
            "already has a chain for tap",
        ] {
            assert!(all.contains(expected), "missing {expected:?} in {all}");
        }
    }

    #[test]
    fn starting_state_is_derived_from_the_chains() {
        let mut slide = slide();
        assert!(starts_hidden(&slide).is_empty());
        slide.set_chain(
            Event::Tap,
            "watch",
            vec![
                Step::of(Action::Show {
                    target: "note".into(),
                }),
                Step::of(Action::Open {
                    target: "demo".into(),
                }),
            ],
        );
        assert_eq!(starts_hidden(&slide), BTreeSet::from(["note"]));
        assert_eq!(popup_only(&slide), BTreeSet::from(["demo"]));
        let sources: Vec<Event> = events_of(&slide.blocks[2]).collect();
        assert_eq!(sources, [Event::Tap, Event::Ended], "a video sends both");
        assert_eq!(
            events_of(&slide.blocks[0]).collect::<Vec<_>>(),
            [Event::Tap]
        );
    }

    #[test]
    fn an_empty_chain_removes_the_interaction() {
        let mut slide = slide();
        slide.set_chain(Event::Tap, "watch", vec![Step::of(Action::Next)]);
        assert_eq!(slide.chain(Event::Tap, "watch").map(<[Step]>::len), Some(1));
        slide.set_chain(Event::Tap, "watch", vec![]);
        assert!(slide.interactions.is_empty());
        assert!(slide.chain(Event::Tap, "watch").is_none());
    }
}

//! A slide's live interaction state — the one dispatcher (R323 part 5,
//! `docs/design/design-system.md` §3).
//!
//! The slide's data says what should happen ([`dpl_doc::interaction`]);
//! [`Live`] is what has happened so far on this visit: which blocks a step
//! showed or hid, which pulse, the pop-up that is open, which videos play,
//! and the steps still waiting their turn. The show and the editor's preview
//! each hold one per slide and [`Live::restart`] it on arrival.
//!
//! - [`Live::dispatch`] queues the chain an event runs: each step is due at
//!   the step before it plus its wait.
//! - [`Live::tick`] runs every step that is due (a video that just ended
//!   sends its own event first), keeps the clip players in step with what the
//!   chains asked for, and hands navigation (next, back) to the host.
//! - The renderer reads the rest: [`Live::hidden`], [`Live::motion`],
//!   [`Live::popup`], [`Live::clip`].
//!
//! Everything but the players is plain state, unit-tested below; the players
//! are the one side effect (ffmpeg, through `dpl_video::clip`), opened only
//! for a video whose file the library has, and dropped (which stops ffmpeg)
//! on close, on restart, and with the `Live`.

use crate::render::RenderMap;
use dpl_coldlight::motion::{self, Motion};
use dpl_doc::interaction::{self, Action, Event, Step};
use dpl_doc::{Block, Slide};
use dpl_video::clip::ClipPlayer;
use std::collections::{BTreeMap, BTreeSet};

/// A navigation step, which only the host (the show) can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Next,
    Back,
}

/// A step that showed or hid a block.
struct Change {
    shown: bool,
    at: f64,
    effect: Option<&'static motion::Effect>,
}

/// The pop-up: which block, since when, moving by what.
struct Opened {
    block: String,
    at: f64,
    effect: Option<&'static motion::Effect>,
}

/// A step waiting its turn.
struct Due {
    at: f64,
    step: Step,
}

/// One slide's interaction state on one visit.
#[derive(Default)]
pub struct Live {
    changes: BTreeMap<String, Change>,
    pulses: BTreeMap<String, (f64, &'static motion::Effect)>,
    popup: Option<Opened>,
    /// What the chains asked of each video: play (true) or stay paused.
    playing: BTreeMap<String, bool>,
    players: BTreeMap<String, ClipPlayer>,
    /// Videos whose end has been sent, so it is sent once.
    ended: BTreeSet<String>,
    queue: Vec<Due>,
    /// The component's own state machine for this visit (M5a): null until
    /// its first tap.
    machine: serde_json::Value,
}

impl Live {
    /// The component's own machine state on this visit (null at rest).
    pub fn machine(&self) -> &serde_json::Value {
        &self.machine
    }

    /// Back to the slide's starting state: nothing changed, nothing open,
    /// nothing queued. Dropping the players stops their ffmpeg.
    pub fn restart(&mut self) {
        *self = Live::default();
    }

    /// Queue the chain `source` runs on `when`, from `now`. False when it
    /// has none — the caller's own rule then applies (a tap goes on to the
    /// next beat).
    pub fn dispatch(&mut self, slide: &Slide, when: Event, source: &str, now: f64) -> bool {
        let Some(run) = slide.chain(when, source) else {
            return false;
        };
        let mut at = now;
        for step in run {
            at += f64::from(step.wait_ms) / 1000.0;
            self.queue.push(Due {
                at,
                step: step.clone(),
            });
        }
        true
    }

    /// Run everything due by `now`, in time order (a chain's own order
    /// among equal times), and return the navigation steps for the host.
    pub fn tick(&mut self, slide: &Slide, now: f64) -> Vec<Nav> {
        let just_ended: Vec<String> = self
            .players
            .iter()
            .filter(|(id, player)| player.ended() && !self.ended.contains(*id))
            .map(|(id, _)| id.clone())
            .collect();
        for id in just_ended {
            self.ended.insert(id.clone());
            self.playing.insert(id.clone(), false);
            self.dispatch(slide, Event::Ended, &id, now);
        }
        let mut nav = Vec::new();
        // Stable: equal times keep the order they were queued in.
        self.queue.sort_by(|a, b| a.at.total_cmp(&b.at));
        let due = self.queue.partition_point(|d| d.at <= now);
        let run: Vec<Due> = self.queue.drain(..due).collect();
        for due in run {
            self.run(slide, &due.step, due.at, &mut nav);
        }
        self.sync_players(slide);
        nav
    }

    fn run(&mut self, slide: &Slide, step: &Step, at: f64, nav: &mut Vec<Nav>) {
        let effect = step.effect_id().and_then(motion::effect);
        match &step.action {
            Action::Next => nav.push(Nav::Next),
            Action::Back => nav.push(Nav::Back),
            Action::Close => self.close(),
            Action::Play { target } => {
                self.playing.insert(target.clone(), true);
                self.ended.remove(target);
            }
            Action::Pause { target } => {
                self.playing.insert(target.clone(), false);
            }
            Action::Show { target } => {
                self.changes.insert(
                    target.clone(),
                    Change {
                        shown: true,
                        at,
                        effect,
                    },
                );
            }
            Action::Hide { target } => {
                self.changes.insert(
                    target.clone(),
                    Change {
                        shown: false,
                        at,
                        effect,
                    },
                );
            }
            Action::Open { target } => {
                self.close();
                self.popup = Some(Opened {
                    block: target.clone(),
                    at,
                    effect,
                });
                // A video opens playing: the pop-up is how it is watched.
                if slide
                    .blocks
                    .iter()
                    .any(|b| b.id() == target && interaction::is_video(b))
                {
                    self.playing.insert(target.clone(), true);
                    self.ended.remove(target);
                }
            }
            Action::Pulse { target } => {
                if let Some(effect) = effect {
                    self.pulses.insert(target.clone(), (at, effect));
                }
            }
        }
    }

    /// Close the pop-up; a video in it stops, and plays from the start when
    /// it opens again.
    pub fn close(&mut self) {
        if let Some(open) = self.popup.take() {
            self.playing.remove(&open.block);
            self.players.remove(&open.block);
            self.ended.remove(&open.block);
        }
    }

    /// Open a player for each video asked to play, and play or pause each
    /// one as asked. A video the library doesn't have gets no player; the
    /// renderer paints its poster or its labelled plate.
    fn sync_players(&mut self, slide: &Slide) {
        for (id, want) in &self.playing {
            match (self.players.get_mut(id), *want) {
                (Some(player), true) if !player.playing() => player.toggle(),
                (Some(player), false) if player.playing() => player.toggle(),
                (Some(_), _) => {}
                (None, true) => {
                    let file = slide.blocks.iter().find_map(|b| match b {
                        Block::Media { id: bid, src, .. } if bid == id => {
                            dpl_video::locate_asset(src)
                        }
                        _ => None,
                    });
                    if let Some(file) = file {
                        self.players.insert(id.clone(), ClipPlayer::open(file));
                    }
                }
                (None, false) => {}
            }
        }
    }

    /// Play video `id` if the chains left it paused, pause it if playing —
    /// a tap on a video in the pop-up.
    pub fn toggle(&mut self, id: &str) {
        let playing = self.playing.get(id).copied().unwrap_or(false);
        self.playing.insert(id.to_owned(), !playing);
        if !playing {
            self.ended.remove(id);
        }
    }

    /// A tap at `at` on `slide`, painted as `map` at beat `step` — the one
    /// rule the show and the editor's preview share. The open pop-up takes
    /// it first: its close mark, or anywhere off its card, closes it; on the
    /// card, the block's own tap chain runs, else its video plays or
    /// pauses. Otherwise the block [`Live::tapped`] names runs its chain.
    /// False leaves the tap to the host's beat rule.
    pub fn tap(
        &mut self,
        map: &RenderMap,
        slide: &Slide,
        step: usize,
        at: egui::Pos2,
        now: f64,
    ) -> bool {
        if let Some(popup) = &map.popup {
            if popup.close.contains(at) || !popup.card.contains(at) {
                self.close();
            } else if !self.dispatch(slide, Event::Tap, &popup.block, now) {
                self.toggle(&popup.block);
            }
            return true;
        }
        if let Some(id) = self.tapped(map, slide, step, at, now) {
            return self.dispatch(slide, Event::Tap, id, now);
        }
        // The component's own machine (M5a) next, given the part under the
        // tap; what it leaves goes to the beat.
        let Some(tap) = crate::registry::machine_of(slide.component_id()) else {
            return false;
        };
        let part = map
            .blocks
            .iter()
            .filter(|(_, rect)| rect.contains(at))
            .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map(|(id, _)| id.as_str());
        tap(&mut self.machine, slide, part, now)
    }

    /// A tap on part `id`, without a place (the `--tap` proof hook, a
    /// pilot): its chain, else the component's own machine with `id` as the
    /// part (M5a). False when neither takes it.
    pub fn tap_on(&mut self, slide: &Slide, id: &str, now: f64) -> bool {
        if self.dispatch(slide, Event::Tap, id, now) {
            return true;
        }
        crate::registry::machine_of(slide.component_id())
            .is_some_and(|tap| tap(&mut self.machine, slide, Some(id), now))
    }

    /// The block a tap at `at` runs a chain on, at beat `step`: the most
    /// specific (smallest) block under it that is shown and has a tap
    /// chain. A line over a full-stage picture wins the tap.
    pub fn tapped<'m>(
        &self,
        map: &'m RenderMap,
        slide: &Slide,
        step: usize,
        at: egui::Pos2,
        now: f64,
    ) -> Option<&'m str> {
        let revealed = |id: &str| {
            slide
                .reveals
                .iter()
                .position(|r| r == id)
                .is_none_or(|p| p < step)
        };
        map.blocks
            .iter()
            .filter(|(id, rect)| {
                rect.contains(at)
                    && revealed(id)
                    && !self.hidden(slide, id, now)
                    && slide.chain(Event::Tap, id).is_some()
            })
            .min_by(|(_, a), (_, b)| a.area().total_cmp(&b.area()))
            .map(|(id, _)| id.as_str())
    }

    /// The block open as the pop-up, if any.
    pub fn popup(&self) -> Option<&str> {
        self.popup.as_ref().map(|open| open.block.as_str())
    }

    /// How the pop-up's card moves in at `now` (rest once it has).
    pub fn popup_motion(&self, now: f64) -> Motion {
        match &self.popup {
            Some(Opened {
                effect: Some(effect),
                at,
                ..
            }) => effect.sample(now, *at, 0),
            _ => Motion::REST,
        }
    }

    /// Whether block `id` is off the stage at `now`: it waits for a `show`,
    /// lives only in the pop-up, or a `hide` has finished with it.
    pub fn hidden(&self, slide: &Slide, id: &str, now: f64) -> bool {
        if interaction::popup_only(slide).contains(id) {
            return true;
        }
        match self.changes.get(id) {
            Some(change) if change.shown => false,
            Some(change) => change
                .effect
                .is_none_or(|effect| !effect.in_flight(now, change.at, 1)),
            None => interaction::starts_hidden(slide).contains(id),
        }
    }

    /// The motion block `id` adds on the stage at `now`: a show's entrance,
    /// a hide's fade, a pulse — multiplied together, rest when none.
    pub fn motion(&self, id: &str, now: f64) -> Motion {
        let mut m = Motion::REST;
        if let Some(change) = self.changes.get(id) {
            if let Some(effect) = change.effect {
                if change.shown {
                    m = combine(m, effect.sample(now, change.at, 0));
                } else {
                    m.alpha *= 1.0 - effect.at(now, change.at, 0).clamp(0.0, 1.0);
                }
            }
        }
        if let Some((at, effect)) = self.pulses.get(id) {
            m = combine(m, effect.sample(now, *at, 0));
        }
        m
    }

    /// The clip player of video `id`, once it has played.
    pub fn clip(&self, id: &str) -> Option<&ClipPlayer> {
        self.players.get(id)
    }

    /// Whether anything is still to happen at `now` — a queued step, an
    /// effect in flight, a video playing — so the host keeps painting.
    pub fn moving(&self, now: f64) -> bool {
        !self.queue.is_empty()
            || self.players.values().any(ClipPlayer::playing)
            || self
                .changes
                .values()
                .any(|c| c.effect.is_some_and(|e| e.in_flight(now, c.at, 1)))
            || self
                .pulses
                .values()
                .any(|(at, e)| e.looped || e.in_flight(now, *at, 1))
            || self
                .popup
                .as_ref()
                .is_some_and(|o| o.effect.is_some_and(|e| e.in_flight(now, o.at, 1)))
    }
}

/// Whether the video block `id` is driven by the chains (played, paused or
/// opened by one) rather than looping behind the slide.
pub fn driven(slide: &Slide, id: &str) -> bool {
    slide
        .interactions
        .iter()
        .flat_map(|i| &i.run)
        .any(|step| match &step.action {
            Action::Play { target } | Action::Pause { target } | Action::Open { target } => {
                target == id
            }
            _ => false,
        })
}

/// Two motions at once: fades multiply, lifts add, sizes multiply.
pub fn combine(a: Motion, b: Motion) -> Motion {
    Motion {
        alpha: a.alpha * b.alpha,
        offset: a.offset + b.offset,
        scale: a.scale * b.scale,
        rotation: a.rotation + b.rotation,
        clip: a.clip.min(b.clip),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R323 part 5 (M5a): with no pop-up and no chain under it, a tap goes
    /// to the component's own machine; once the machine is done (every
    /// item ticked), the tap is left for the beat. A new visit starts at
    /// rest.
    #[test]
    fn a_tap_reaches_the_components_machine_before_the_beat() {
        let mut slide = Slide::new("checklist@1");
        slide.blocks = vec![Block::Data {
            id: "items".into(),
            value: serde_json::json!(["one", "two"]),
        }];
        let map = RenderMap {
            background: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)),
            blocks: Vec::new(),
            popup: None,
        };
        let at = egui::pos2(50.0, 50.0);
        let mut live = Live::default();
        assert!(live.machine().is_null(), "at rest");
        assert!(live.tap(&map, &slide, 0, at, 1.0));
        assert!(live.tap(&map, &slide, 0, at, 2.0));
        assert!(!live.tap(&map, &slide, 0, at, 3.0), "done: the beat has it");
        assert_eq!(live.machine()["checked_at"], serde_json::json!([1.0, 2.0]));
        live.restart();
        assert!(live.machine().is_null(), "a new visit starts at rest");
        let plain = Slide::new("title@1");
        assert!(
            !live.tap(&map, &plain, 0, at, 4.0),
            "no machine: the beat has it"
        );
    }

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

    /// A slide whose video file the library doesn't have, so no player
    /// (and no ffmpeg) ever starts in a test.
    fn slide() -> Slide {
        let mut slide = Slide::new("title@1");
        slide.blocks = vec![
            text("watch"),
            text("note"),
            text("aside"),
            Block::Media {
                id: "demo".into(),
                preset: None,
                tone: None,
                show: "video".into(),
                src: "no-such-folder/demo.mp4".into(),
                fit: None,
                poster: None,
                enter: None,
                unlinked_from: None,
            },
        ];
        slide
    }

    fn step(action: Action, wait_ms: u32) -> Step {
        Step {
            action,
            effect: None,
            wait_ms,
        }
    }

    #[test]
    fn a_block_without_a_chain_leaves_the_tap_to_the_host() {
        let slide = slide();
        let mut live = Live::default();
        assert!(!live.dispatch(&slide, Event::Tap, "watch", 0.0));
        assert!(live.tick(&slide, 0.0).is_empty());
        assert!(!live.moving(0.0));
    }

    #[test]
    fn a_chain_runs_in_order_and_waits_its_turn() {
        let mut slide = slide();
        slide.set_chain(
            Event::Tap,
            "watch",
            vec![
                step(
                    Action::Pulse {
                        target: "watch".into(),
                    },
                    0,
                ),
                step(
                    Action::Open {
                        target: "demo".into(),
                    },
                    300,
                ),
                step(Action::Next, 500),
            ],
        );
        let mut live = Live::default();
        assert!(live.dispatch(&slide, Event::Tap, "watch", 10.0));
        assert!(live.tick(&slide, 10.0).is_empty(), "only the pulse is due");
        assert_ne!(live.motion("watch", 10.1).scale, 1.0, "the pulse moves it");
        assert_eq!(live.popup(), None);
        assert!(live.tick(&slide, 10.29).is_empty());
        assert!(live.tick(&slide, 10.3).is_empty());
        assert_eq!(live.popup(), Some("demo"), "300 ms later the pop-up opens");
        assert!(live.moving(10.3));
        assert_eq!(
            live.tick(&slide, 10.8),
            [Nav::Next],
            "then the host goes on"
        );
        assert!(live.tick(&slide, 11.0).is_empty(), "each step runs once");
    }

    #[test]
    fn show_hide_and_the_popup_change_what_the_stage_paints() {
        let mut slide = slide();
        slide.set_chain(
            Event::Tap,
            "watch",
            vec![
                step(
                    Action::Show {
                        target: "note".into(),
                    },
                    0,
                ),
                step(
                    Action::Hide {
                        target: "aside".into(),
                    },
                    0,
                ),
            ],
        );
        slide.set_chain(
            Event::Tap,
            "note",
            vec![step(
                Action::Open {
                    target: "demo".into(),
                },
                0,
            )],
        );
        let mut live = Live::default();
        assert!(live.hidden(&slide, "note", 0.0), "a show's target waits");
        assert!(!live.hidden(&slide, "aside", 0.0));
        assert!(
            live.hidden(&slide, "demo", 0.0),
            "an open's target lives in the pop-up"
        );

        live.dispatch(&slide, Event::Tap, "watch", 1.0);
        live.tick(&slide, 1.0);
        assert!(!live.hidden(&slide, "note", 1.0));
        assert!(live.motion("note", 1.0).alpha < 1.0, "it pops in");
        assert!(!live.hidden(&slide, "aside", 1.0), "the hide fades first…");
        // enter-fade waits 0.3 s, then fades over 0.5 s.
        assert!(live.motion("aside", 1.5).alpha < 1.0);
        assert!(!live.hidden(&slide, "aside", 1.5));
        assert!(live.hidden(&slide, "aside", 10.0), "…then it is gone");
        assert_eq!(live.motion("note", 10.0).alpha, 1.0, "and the show rests");

        live.dispatch(&slide, Event::Tap, "note", 11.0);
        live.tick(&slide, 11.0);
        assert_eq!(live.popup(), Some("demo"));
        assert!(
            live.hidden(&slide, "demo", 11.0),
            "still never on the stage"
        );
        live.close();
        assert_eq!(live.popup(), None);

        live.restart();
        assert!(
            live.hidden(&slide, "note", 12.0),
            "restart is the starting state"
        );
        assert!(!live.hidden(&slide, "aside", 12.0));
    }

    #[test]
    fn a_missing_video_opens_no_player_and_close_forgets_it() {
        let mut slide = slide();
        slide.set_chain(
            Event::Tap,
            "watch",
            vec![step(
                Action::Open {
                    target: "demo".into(),
                },
                0,
            )],
        );
        let mut live = Live::default();
        live.dispatch(&slide, Event::Tap, "watch", 0.0);
        live.tick(&slide, 0.0);
        assert_eq!(live.popup(), Some("demo"));
        assert!(live.clip("demo").is_none(), "no file, no ffmpeg");
        assert!(driven(&slide, "demo"));
        assert!(!driven(&slide, "watch"));
        live.close();
        assert!(live.playing.is_empty(), "closing stops its video");
    }

    #[test]
    fn a_tap_goes_to_the_smallest_shown_block_with_a_chain() {
        let mut slide = slide();
        slide.set_chain(Event::Tap, "watch", vec![step(Action::Next, 0)]);
        slide.set_chain(Event::Tap, "demo", vec![step(Action::Back, 0)]);
        slide.reveals = vec!["note".into()];
        slide.set_chain(Event::Tap, "note", vec![step(Action::Next, 0)]);
        let stage = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
        let line = egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(50.0, 10.0));
        let low = egui::Rect::from_min_size(egui::pos2(10.0, 40.0), egui::vec2(50.0, 10.0));
        let map = RenderMap {
            background: stage,
            blocks: vec![
                ("watch".into(), line),
                ("note".into(), low),
                ("aside".into(), low),
                ("demo".into(), stage),
            ],
            popup: None,
        };
        let live = Live::default();
        let at = |x, y| live.tapped(&map, &slide, 0, egui::pos2(x, y), 0.0);
        assert_eq!(
            at(20.0, 15.0),
            Some("watch"),
            "the line over the video wins"
        );
        assert_eq!(at(90.0, 90.0), Some("demo"), "elsewhere the video takes it");
        assert_eq!(
            at(20.0, 45.0),
            Some("demo"),
            "an unrevealed line never does"
        );
        assert_eq!(
            live.tapped(&map, &slide, 1, egui::pos2(20.0, 45.0), 0.0),
            Some("note"),
            "once revealed, it does"
        );
    }

    #[test]
    fn navigation_goes_to_the_host_and_back_is_back() {
        let mut slide = slide();
        slide.set_chain(Event::Tap, "watch", vec![step(Action::Back, 0)]);
        let mut live = Live::default();
        live.dispatch(&slide, Event::Tap, "watch", 0.0);
        assert_eq!(live.tick(&slide, 0.0), [Nav::Back]);
    }
}

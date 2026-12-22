//! RevealList — tap-to-reveal beat list. One tap, one line, holds forever.
//!
//! Presenter-paced build-up (carried): the WHOLE stage is the tap target so
//! the presenter never hunts for a button; every revealed line pops in on
//! `reveal-pop` (tap feedback — no settle delay); unrevealed items keep
//! ghost plates so the layout is a stable rest state at every count.
//!
//! `paint.rs` paints it from the slide; `state.rs` is its own state machine
//! (R323 part 5, M5a).

pub mod paint;
pub mod state;

crate::component_contract!(include_str!("component.json"));

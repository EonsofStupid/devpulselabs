//! Checklist — tap to tick items off, one at a time, with a progress meter
//! that fills as you go. Presenter law: the WHOLE stage is the tap target, so
//! tapping checks the next open item (never hunt for a box); each check pops
//! on `reward-pulse` and holds. The bottom `bar` block shows how far you are.
//!
//! `paint.rs` paints it from the slide; `state.rs` is its own state machine
//! (R323 part 5, M5a).

pub mod paint;
pub mod state;

crate::component_contract!(include_str!("component.json"));

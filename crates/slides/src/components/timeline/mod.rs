//! Timeline — a horizontal run of milestones on a baseline that draws itself
//! in, dots popping in order, labels alternating above/below so they never
//! collide. The "how we got here" slide. Class: animation (pure clock
//! function — sweeps once on the settle, then rests).
//!
//! The renderer paints the heading (the contract's layout); `paint.rs`
//! paints the line and its stops.

pub mod paint;

crate::component_contract!(include_str!("component.json"));

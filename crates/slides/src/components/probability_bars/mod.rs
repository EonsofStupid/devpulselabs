//! ProbabilityBars — ranked next-word predictions ("Call the next word").
//!
//! Layout chart (no 960×540 stage — rows are typography-first, like the
//! original's fluid HTML). Upgrades: bars grow in with a stagger; the top
//! prediction wears a tone halo painted as layered translucent rings (crisp
//! falloff, no blur); the joke tail keeps its magenta.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

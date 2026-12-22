//! RadialProgress — a full-circle progress ring that sweeps to a percent,
//! a toned arc over a hairline track with a big center number. The clean
//! single-metric "we're N% there" instrument.
//!
//! Presenter law: the ring sweeps once as a pure clock function, then rests.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

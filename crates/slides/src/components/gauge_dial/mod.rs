//! GaugeDial — a 180° dial that sweeps a needle to a value, with a toned
//! value arc over a hairline track, end ticks, and a big center readout. The
//! "how full / how fast / how hot" single-number instrument.
//!
//! Presenter law: the sweep is a pure clock function — settles once, rests.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

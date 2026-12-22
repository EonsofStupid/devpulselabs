//! LineTrend — one or two series over time ("where it's heading").
//!
//! Upgrades: the line is a crisp mesh stroke along a true monotone curve
//! (no overshoot — a data floor never dips), DRAWN IN point-by-point as a
//! function of the clock; the area wash underneath is a per-vertex gradient
//! fading to the baseline.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

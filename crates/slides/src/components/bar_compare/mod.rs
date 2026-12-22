//! BarCompare — labeled value bars (the receipts chart, EOS-001 CH02).
//!
//! Upgrades: bars are solid pool color with a per-vertex gradient sheen on
//! the upper band (crisp, no blur), rising in with the ported 120ms stagger
//! as a pure function of the clock; the display value lands above each bar
//! in its paint color.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

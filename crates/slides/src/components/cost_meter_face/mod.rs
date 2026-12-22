//! CostMeterFace — the STATIC meter visual (arc + needle + readout).
//!
//! Deliberately non-interactive, carried: the interactive `cost-meter`
//! template is the mechanic; this face is the picture. Upgrades: the arc is
//! a crisp mesh stroke, the fill SWEEPS to its level once (then rests), and
//! the needle tracks the sweep — a real gauge, not a dasharray trick.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

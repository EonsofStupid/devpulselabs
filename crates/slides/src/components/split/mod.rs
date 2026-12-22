//! Split panel — the then→now A/B panel. Class: split.
//!
//! Convention carried verbatim: LEFT = then / hype, RIGHT = now / truth.
//! Moving right = moving into truth. Columns fade in left-then-right on the
//! settle; the highlighted side (the `accent` axis) wears the colour's ring.
//!
//! The renderer paints the heading (the contract's layout); `paint.rs`
//! paints the columns.

pub mod paint;

crate::component_contract!(include_str!("component.json"));

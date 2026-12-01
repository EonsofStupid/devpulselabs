//! Agenda — a numbered running order: a heading and N rows, each a tone
//! number chip, a title, and a one-line sub. Everything is shown (static —
//! this is the "here's where we're going" board, not a reveal). Rows fade in
//! staggered on the settle, then rest.
//!
//! The renderer paints the heading (the contract's layout); `paint.rs`
//! paints the rows.

pub mod paint;

crate::component_contract!(include_str!("component.json"));

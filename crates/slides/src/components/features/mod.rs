//! Feature grid — a 2×2 board of feature cards, each a tone glyph badge, a
//! title, and a one-line description. The "here's what's in the box" slide;
//! cards fade in on a diagonal stagger.
//!
//! The renderer paints the heading (the contract's layout); `paint.rs`
//! paints the cards.

pub mod paint;

crate::component_contract!(include_str!("component.json"));

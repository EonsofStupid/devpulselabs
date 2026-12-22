//! StackLayers — "the stack, laid bare": frontier API vs local box.
//!
//! Two labeled columns of layer cards. Upgrades: cards are painted plates —
//! raised fill, crisp hairline, a faint top sheen — and the bottom layer
//! (the one you own) gets the tone wash + tone edge treatment the old
//! glass-strong approximated. Layers fade in bottom-up, staggered.
//!
//! `paint.rs` paints the chart from the slide (R311 M4).

pub mod paint;

crate::component_contract!(include_str!("component.json"));

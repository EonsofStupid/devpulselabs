//! Compare — a head-to-head A/B: two panels, each a name, a toned strength
//! meter, and a short list of points, with a "VS" chip in the gutter. The
//! side-by-side call the split class exists for — pick this over `split`
//! when both sides are contenders (not then→now).
//!
//! The renderer paints the heading (the contract's layout); `paint.rs`
//! paints the columns.

pub mod paint;

crate::component_contract!(include_str!("component.json"));

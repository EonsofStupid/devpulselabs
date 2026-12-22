//! DonutShare — share-of-whole donut ("where inference runs").
//!
//! The vector engine's birth certificate. Upgrades over the SVG original:
//! arcs are crisp ring-sector MESHES with a radial gradient (inner edge one
//! ladder step lighter — sprite depth, no blur); slices SWEEP in, staggered,
//! as a pure function of the clock (presenter law: after the sweep, rest);
//! and slices are TAPPABLE — a tap explodes the slice and puts its readout
//! in the center; tapping again returns to the authored center.
//!
//! `paint.rs` paints it from the slide; `state.rs` is its own state machine
//! (R323 part 5, M5a).

pub mod paint;
pub mod state;

crate::component_contract!(include_str!("component.json"));

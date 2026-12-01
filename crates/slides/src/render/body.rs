//! The body: the part of a slide its component paints itself (R311 M2).
//!
//! The renderer paints the column — the words the layout names — and hands
//! the room under it to the component's `paint.rs`, with everything that
//! painter may read. A painter returns where each item landed, so the editor
//! can select one (`<slot>/<n>`).

use dpl_coldlight::Fluid;
use egui::{Color32, Painter, Rect};
use serde_json::Value;

/// What a component's painter gets: where to paint, at what scale, in what
/// colour, from which slide, at what moment.
pub struct Body<'a> {
    pub painter: &'a Painter,
    /// The room under the column, inside the stage's safe area.
    pub rect: Rect,
    pub fluid: Fluid,
    /// The card's own colour: its look's, its Colour prop's, else the
    /// background's accent.
    pub accent: Color32,
    /// The slide as resolved for paint: its blocks, props and variant.
    pub slide: &'a dpl_doc::Slide,
    pub now: f64,
    /// When this slide's clock started — every entrance counts from here.
    pub t0: f64,
}

/// One component's painter: paints the body and returns one rect per item,
/// keyed `<slot>/<n>`.
pub type Paint = fn(&Body) -> Vec<(String, Rect)>;

impl Body<'_> {
    /// The items of list slot `slot`: empty when the slide has none.
    pub fn items(&self, slot: &str) -> &[Value] {
        self.slide.items(slot)
    }

    /// The one factor an item's contents shrink by so `needed` fits in
    /// `room` (1.0 when it already fits): on a small stage the type stops
    /// shrinking at its floor, so a painter scales its item down instead of
    /// letting it spill out of its own box.
    pub fn fit(room: f32, needed: f32) -> f32 {
        if needed > 0.0 {
            (room / needed).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Ask for another frame while an entrance is still moving.
    pub fn repaint_while(&self, moving: bool) {
        if moving {
            self.painter.ctx().request_repaint();
        }
    }
}

/// The words of field `field` of one list item; "" when absent.
pub fn words<'v>(item: &'v Value, field: &str) -> &'v str {
    item.get(field).and_then(Value::as_str).unwrap_or("")
}

/// The id the editor selects item `n` of slot `slot` by.
pub fn item_id(slot: &str, n: usize) -> String {
    format!("{slot}/{n}")
}

/// Item `n` of slot `slot`, from an id [`item_id`] made.
pub fn item_of(id: &str) -> Option<(&str, usize)> {
    let (slot, n) = id.split_once('/')?;
    Some((slot, n.parse().ok()?))
}

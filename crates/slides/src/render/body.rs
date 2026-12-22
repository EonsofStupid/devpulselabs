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
    /// The component's own machine state for this visit (R323 part 5,
    /// M5a); null at rest. Read it with [`Body::state`].
    pub state: &'a Value,
}

/// One component's painter: paints the body and returns one rect per item,
/// keyed `<slot>/<n>`.
pub type Paint = fn(&Body) -> Vec<(String, Rect)>;

impl Body<'_> {
    /// The component's machine state: the visit's in the show, the live
    /// preview and the gallery card; its default at rest.
    pub fn state<M: crate::machine::Machine>(&self) -> M {
        crate::machine::read(self.state)
    }

    /// The items of list slot `slot`: empty when the slide has none.
    pub fn items(&self, slot: &str) -> &[Value] {
        self.slide.items(slot)
    }

    /// Object slot `slot` (a column, R311 M3); `None` when the slide has
    /// none. A painter keys its rect by the slot itself: a column is its
    /// block.
    pub fn object(&self, slot: &str) -> Option<&Value> {
        self.slide.object(slot)
    }

    /// The words of text slot `slot`, drawn by the painter in its own voice
    /// (a chart's unit, a dial's readout, R311 M4); "" when absent.
    pub fn words(&self, slot: &str) -> &str {
        self.slide
            .block(slot)
            .and_then(dpl_doc::Block::words)
            .map_or("", |words| words.text)
    }

    /// The number data slot `slot` holds (a dial's fraction); 0 when
    /// absent.
    pub fn number(&self, slot: &str) -> f32 {
        self.slide.number(slot).unwrap_or(0.0) as f32
    }

    /// The slide's Colour prop as a tone, else the contract's default, for
    /// a chart's series colours (R311 M4); cyan when neither names one.
    pub fn tone(&self) -> dpl_coldlight::Tone {
        let own = self.slide.props.get("tone").and_then(Value::as_str);
        let default = || {
            crate::registry::contract_of(self.slide.component_id())?
                .props
                .iter()
                .find(|prop| prop.id == "tone")?
                .default
                .as_str()
        };
        own.or_else(default)
            .and_then(dpl_doc::component::tone_from_id)
            .unwrap_or(dpl_coldlight::Tone::Cyan)
    }

    /// The option the slide chose on variant axis `id`, else the
    /// contract's default; "" when the component has no such axis.
    pub fn axis(&self, id: &str) -> &str {
        if let Some(option) = self.slide.variant.get(id) {
            return option;
        }
        crate::registry::contract_of(self.slide.component_id())
            .and_then(|contract| contract.variant_axes.iter().find(|axis| axis.id == id))
            .map_or("", |axis| axis.default.as_str())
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

    /// `text` laid out in `role` at `size`, wrapping within `width`, so a
    /// long line stays inside its column (R311 M3).
    pub fn wrap(
        &self,
        text: &str,
        role: dpl_coldlight::TypeRole,
        size: f32,
        color: Color32,
        width: f32,
    ) -> std::sync::Arc<egui::Galley> {
        self.painter.layout(
            text.to_owned(),
            dpl_coldlight::type_id(role, size),
            color,
            width.max(1.0),
        )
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

/// The lines of list-of-text field `field` of one item or column; empty
/// when absent.
pub fn lines<'v>(item: &'v Value, field: &str) -> Vec<&'v str> {
    item.get(field)
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |lines| {
            lines.iter().filter_map(Value::as_str).collect()
        })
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

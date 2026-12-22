//! The ring: slices sweep in from 12 o'clock, each labelled outside the
//! ring with its share; the centre shows the authored words, or the
//! pulled-out slice's share (the machine, `state.rs`).

use super::state::State;
use crate::chart::stage::{ChartStage, LOGICAL_H, LOGICAL_W};
use crate::chart::tone_cycle::series_tone;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight::{self as cl, Tone};
use dpl_vector::ring_sector;
use egui::{Align2, Rect};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let slices = body.items("slices");
    let base = body.tone();
    let tone_of = |i: usize| {
        dpl_doc::component::tone_from_id(words(&slices[i], "tone"))
            .unwrap_or_else(|| series_tone(i, base))
    };
    let value_of = |slice: &serde_json::Value| {
        slice
            .get("value")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32
    };
    let selected = body.state::<State>().selected.filter(|i| *i < slices.len());

    let center = stage.pt(LOGICAL_W * 0.5, LOGICAL_H * 0.5);
    let radius = stage.len((LOGICAL_W.min(LOGICAL_H)) * 0.5 - 48.0);
    let r_in = radius * 0.62;
    let total: f32 = slices.iter().map(value_of).sum::<f32>().max(f32::EPSILON);
    const PAD: f32 = 0.02; // radians shaved off each slice edge (ported)
    const EXPLODE: f32 = 10.0; // logical offset of the selected slice
    let mut parts = Vec::with_capacity(slices.len() + 2);

    // Geometry + the sweep. Angles start at 12 o'clock, clockwise.
    let sweep = cl::motion::CHART_SWEEP;
    body.repaint_while(sweep.in_flight(now, t0, slices.len()));
    let mut a = -FRAC_PI_2;
    for (i, slice) in slices.iter().enumerate() {
        let full = (value_of(slice) / total) * TAU;
        let progress = sweep.at(now, t0, i);
        let a0 = a + PAD * 0.5;
        let a1 = a + (full - PAD * 0.5).max(PAD) * progress;
        let tone = tone_of(i);
        let (inner, outer) = slice_colors(tone);
        let bisector = egui::Vec2::angled(a + full * 0.5);
        let c = if selected == Some(i) {
            center + bisector * stage.len(EXPLODE)
        } else {
            center
        };
        painter.add(egui::Shape::mesh(ring_sector(
            c, r_in, radius, a0, a1, inner, outer,
        )));

        // The datum label rides outside the ring, anchored AWAY from it:
        // right-side labels grow rightward, left-side leftward — text
        // never crosses back over the arcs.
        let label_at = center + bisector * (radius * 1.06 + stage.len(18.0));
        let pct = ((value_of(slice) / total) * 100.0).round() as i32;
        let galley = painter.layout_no_wrap(
            crate::elements::eyebrow::tracked(&format!("{} · {}%", words(slice, "label"), pct)),
            cl::type_id(cl::TypeRole::Mono, stage.len(17.0)),
            cl::ink::BASE,
        );
        // Anchor away from the ring, then CLAMP fully inside the stage —
        // a label never crosses the arcs and never leaves the slide.
        let size = galley.size();
        let mut pos = if bisector.x.abs() < 0.35 {
            egui::pos2(
                label_at.x - size.x * 0.5,
                if bisector.y < 0.0 {
                    label_at.y - size.y
                } else {
                    label_at.y
                },
            )
        } else if bisector.x > 0.0 {
            egui::pos2(label_at.x, label_at.y - size.y * 0.5)
        } else {
            egui::pos2(label_at.x - size.x, label_at.y - size.y * 0.5)
        };
        pos.x = pos.x.clamp(stage.rect.min.x, stage.rect.max.x - size.x);
        pos.y = pos.y.clamp(stage.rect.min.y, stage.rect.max.y - size.y);
        painter.galley(pos, galley, cl::ink::BASE);

        // The slice's tap target: a square on the middle of its band.
        let band = radius - r_in;
        let mid = c + bisector * (r_in + band * 0.5);
        parts.push((
            item_id("slices", i),
            Rect::from_center_size(mid, egui::vec2(band, band)).intersect(stage.rect),
        ));
        a += full;
    }

    // Center readout: the authored center, or the pulled-out slice's.
    match selected {
        Some(i) => {
            let pct = ((value_of(&slices[i]) / total) * 100.0).round() as i32;
            stage.display_text(
                painter,
                (LOGICAL_W * 0.5, LOGICAL_H * 0.5 - 14.0),
                Align2::CENTER_CENTER,
                &format!("{pct}%"),
                58.0,
                tone_of(i).color(),
            );
            stage.mono_label(
                painter,
                (LOGICAL_W * 0.5, LOGICAL_H * 0.5 + 34.0),
                Align2::CENTER_CENTER,
                words(&slices[i], "label"),
                13.0,
                cl::ink::MUTED,
            );
        }
        None => {
            let words_at = body.words("center");
            if !words_at.is_empty() {
                let at = stage.display_text(
                    painter,
                    (LOGICAL_W * 0.5, LOGICAL_H * 0.5 - 10.0),
                    Align2::CENTER_CENTER,
                    words_at,
                    58.0,
                    base.color(),
                );
                parts.push(("center".to_owned(), at));
            }
            // Sized to stay inside the hole (the note is the longest line).
            let note = body.words("center_note");
            if !note.is_empty() {
                let at = stage.mono_label(
                    painter,
                    (LOGICAL_W * 0.5, LOGICAL_H * 0.5 + 36.0),
                    Align2::CENTER_CENTER,
                    note,
                    12.0,
                    cl::ink::MUTED,
                );
                parts.push(("center_note".to_owned(), at));
            }
        }
    }
    parts
}

/// Slice fill: outer = the tone's 400 step, inner = 300 (one step lighter —
/// the radial sheen that makes the ring read as a solid object).
fn slice_colors(tone: Tone) -> (egui::Color32, egui::Color32) {
    let ramp = cl::ramp(tone.hue_id()).expect("tone hue is in the pool");
    (ramp.steps[cl::STEP_500 - 2], ramp.steps[cl::STEP_500 - 1])
}

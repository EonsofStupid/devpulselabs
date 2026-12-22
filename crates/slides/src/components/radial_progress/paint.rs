//! The ring: a full track and the value arc from 12 o'clock, sweeping in
//! once, with the live percent counting up in its middle over the label.

use crate::chart::stage::{ChartStage, LOGICAL_H, LOGICAL_W};
use crate::render::body::Body;
use dpl_coldlight as cl;
use dpl_vector::arc_stroke;
use egui::{Align2, Rect};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let sweep = cl::motion::CHART_SWEEP;
    body.repaint_while(sweep.in_flight(now, t0, 1));
    let p = sweep.at(now, t0, 0).clamp(0.0, 1.0);
    let frac = body.number("frac").clamp(0.0, 1.0) * p;

    let center = stage.pt(LOGICAL_W * 0.5, LOGICAL_H * 0.5);
    let radius = stage.len(LOGICAL_H * 0.36);
    let width = stage.len(26.0);
    let tone = body.tone().color();

    // Full track, then the value arc from 12 o'clock clockwise.
    painter.add(egui::Shape::mesh(arc_stroke(
        center,
        radius,
        width,
        0.0,
        TAU,
        cl::surface::WELL,
    )));
    if frac > 0.001 {
        let start = -FRAC_PI_2;
        painter.add(egui::Shape::mesh(arc_stroke(
            center,
            radius,
            width,
            start,
            start + TAU * frac,
            tone,
        )));
    }

    // Center readout: the live percent (counts up with the sweep).
    let pct = (frac * 100.0).round() as i32;
    stage.display_text(
        painter,
        (LOGICAL_W * 0.5, LOGICAL_H * 0.5 - 12.0),
        Align2::CENTER_CENTER,
        &format!("{pct}%"),
        72.0,
        tone,
    );
    // The ring is its value's tap target.
    let reach = radius + width * 0.5;
    let ring =
        Rect::from_center_size(center, egui::vec2(reach * 2.0, reach * 2.0)).intersect(stage.rect);
    let mut parts = vec![("frac".to_owned(), ring)];
    let label = body.words("label");
    if !label.is_empty() {
        let at = stage.mono_label(
            painter,
            (LOGICAL_W * 0.5, LOGICAL_H * 0.5 + 44.0),
            Align2::CENTER_CENTER,
            label,
            13.0,
            cl::ink::MUTED,
        );
        parts.push(("label".to_owned(), at));
    }
    parts
}

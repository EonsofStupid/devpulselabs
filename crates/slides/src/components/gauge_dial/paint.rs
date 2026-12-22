//! The gauge: a top semicircle that sweeps to its value once, a needle, and
//! the readout and label under its hub.

use crate::chart::stage::{ChartStage, LOGICAL_H, LOGICAL_W};
use crate::render::body::Body;
use dpl_coldlight as cl;
use dpl_vector::arc_stroke;
use egui::{Align2, Rect, Stroke, Vec2};
use std::f32::consts::PI;

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let sweep = cl::motion::GAUGE_SWEEP;
    body.repaint_while(sweep.in_flight(now, t0, 1));
    let p = sweep.at(now, t0, 0).clamp(0.0, 1.0);
    let frac = body.number("frac").clamp(0.0, 1.0) * p;

    // The dial: top semicircle. Center sits low so the arc has headroom.
    let center = stage.pt(LOGICAL_W * 0.5, LOGICAL_H * 0.66);
    let radius = stage.len(LOGICAL_H * 0.42);
    let width = stage.len(22.0);
    let tone = body.tone().color();

    // Track (full span) then the toned value arc. θ: PI (left) → 2*PI
    // (right) sweeps across the TOP in egui's y-down space.
    painter.add(egui::Shape::mesh(arc_stroke(
        center,
        radius,
        width,
        PI,
        2.0 * PI,
        cl::surface::WELL,
    )));
    if frac > 0.001 {
        painter.add(egui::Shape::mesh(arc_stroke(
            center,
            radius,
            width,
            PI,
            PI + PI * frac,
            tone,
        )));
    }

    // End ticks at the two ends of the span.
    for end in [PI, 2.0 * PI] {
        let dir = Vec2::angled(end);
        let a = center + dir * (radius - width);
        let b = center + dir * (radius + width * 0.4);
        painter.line_segment([a, b], Stroke::new(1.5, cl::surface::HAIRLINE));
    }

    // The needle.
    let na = PI + PI * frac;
    let tip = center + Vec2::angled(na) * (radius - width * 0.5);
    painter.line_segment([center, tip], Stroke::new(stage.len(4.0), tone));
    painter.circle_filled(center, stage.len(9.0), cl::ink::STRONG);
    painter.circle_stroke(center, stage.len(9.0), Stroke::new(2.0, tone));

    // The dial is its value's tap target.
    let reach = radius + width;
    let dial = Rect::from_min_max(
        egui::pos2(center.x - reach, center.y - reach),
        egui::pos2(center.x + reach, center.y),
    )
    .intersect(stage.rect);
    let mut parts = vec![("frac".to_owned(), dial)];

    // Center readout.
    let value = body.words("value");
    if !value.is_empty() {
        let at = stage.display_text(
            painter,
            (LOGICAL_W * 0.5, LOGICAL_H * 0.72),
            Align2::CENTER_CENTER,
            value,
            64.0,
            tone,
        );
        parts.push(("value".to_owned(), at));
    }
    let label = body.words("label");
    if !label.is_empty() {
        let at = stage.mono_label(
            painter,
            (LOGICAL_W * 0.5, LOGICAL_H * 0.86),
            Align2::CENTER_CENTER,
            label,
            14.0,
            cl::ink::MUTED,
        );
        parts.push(("label".to_owned(), at));
    }
    parts
}

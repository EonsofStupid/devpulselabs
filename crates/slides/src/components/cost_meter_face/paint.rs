//! The cost meter: a semicircle gauge that fills to its level once, then
//! rests (presenter law), a needle on the fill's edge, and the readout and
//! label under it.

use crate::chart::stage::{ChartStage, LOGICAL_W};
use crate::render::body::Body;
use dpl_coldlight as cl;
use dpl_vector::arc_stroke;
use egui::{Align2, Rect};
use std::f32::consts::PI;

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);

    // Semicircle gauge: center low on the stage, opening upward.
    let center = stage.pt(LOGICAL_W * 0.5, 380.0);
    let r = stage.len(280.0);
    let width = stage.len(30.0);
    let a_start = PI; // left horizon
    let a_end = 2.0 * PI; // right horizon (clockwise over the top)

    // Track.
    painter.add(egui::Shape::mesh(arc_stroke(
        center,
        r,
        width,
        a_start,
        a_end,
        cl::surface::RAISED,
    )));
    // Fill sweeps to the level once, then rests (presenter law).
    // gauge-sweep carries its authored 0.2s delay in the token.
    let sweep = cl::motion::GAUGE_SWEEP.at(now, t0, 0);
    body.repaint_while(cl::motion::GAUGE_SWEEP.in_flight(now, t0, 1));
    let level = body.number("level").clamp(0.0, 1.0) * sweep;
    let paint = body.tone().color();
    painter.add(egui::Shape::mesh(arc_stroke(
        center,
        r,
        width,
        a_start,
        a_start + PI * level,
        paint,
    )));

    // Needle tracks the fill edge.
    let angle = a_start + PI * level;
    let dir = egui::Vec2::angled(angle);
    painter.line_segment(
        [center + dir * (r * 0.35), center + dir * (r - width)],
        egui::Stroke::new(stage.len(6.0), cl::ink::STRONG),
    );
    painter.circle_filled(center, stage.len(10.0), cl::ink::STRONG);

    // The gauge is its level's tap target.
    let reach = r + width * 0.5;
    let gauge = Rect::from_min_max(
        egui::pos2(center.x - reach, center.y - reach),
        egui::pos2(center.x + reach, center.y),
    )
    .intersect(stage.rect);
    let mut parts = vec![("level".to_owned(), gauge)];

    // Readout + label under the gauge.
    let readout = body.words("readout");
    if !readout.is_empty() {
        let at = stage.display_text(
            painter,
            (LOGICAL_W * 0.5, 452.0),
            Align2::CENTER_TOP,
            readout,
            56.0,
            paint,
        );
        parts.push(("readout".to_owned(), at));
    }
    let label = body.words("label");
    if !label.is_empty() {
        let at = stage.mono_label(
            painter,
            (LOGICAL_W * 0.5, 516.0),
            Align2::CENTER_TOP,
            label,
            17.0,
            cl::ink::MUTED,
        );
        parts.push(("label".to_owned(), at));
    }
    parts
}

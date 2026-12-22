//! The lines: a monotone curve per series drawing in from the left with a
//! wash under it, its name at its right-hand end in its own colour; the
//! marks sit under the axis.

use crate::chart::stage::ChartStage;
use crate::chart::tone_cycle::series_tone;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use dpl_vector::{area_fill, polyline_stroke, sample_monotone};
use egui::{Align2, Pos2, Rect};
use serde_json::Value;

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let labels = body.items("labels");
    let series = body.items("series");
    let base = body.tone();
    let (x0, y0, x1, y1) = stage.plot();
    let w = x1 - x0;
    let h = y1 - y0;
    let mut parts = Vec::with_capacity(labels.len() + series.len() + 1);

    let unit = body.words("unit");
    if !unit.is_empty() {
        let at = stage.mono_label(
            painter,
            ((x0 + x1) * 0.5, y0 - 4.0),
            Align2::CENTER_BOTTOM,
            unit,
            17.0,
            cl::ink::MUTED,
        );
        parts.push(("unit".to_owned(), at));
    }
    painter.line_segment(
        [stage.pt(x0, y1), stage.pt(x1, y1)],
        egui::Stroke::new(stage.len(2.0), stage.hairline()),
    );

    // Point scale on x, linear on y (ported).
    let values = |s: &Value| -> Vec<f32> {
        s.get("values")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |vs| {
                vs.iter()
                    .filter_map(Value::as_f64)
                    .map(|v| v as f32)
                    .collect()
            })
    };
    let nx = labels.len().max(2) as f32 - 1.0;
    let max_v = series.iter().flat_map(|s| values(s)).fold(0.0f32, f32::max) * 1.1;

    for (j, label) in labels.iter().enumerate() {
        let at = stage.mono_label(
            painter,
            (x0 + w * (j as f32 / nx), y1 + 20.0),
            Align2::CENTER_TOP,
            label.as_str().unwrap_or_else(|| words(label, "label")),
            17.0,
            cl::ink::MUTED,
        );
        parts.push((item_id("labels", j), at));
    }

    let draw_fx = cl::motion::CHART_DRAW;
    body.repaint_while(draw_fx.in_flight(now, t0, series.len()));
    for (i, s) in series.iter().enumerate() {
        let tone = dpl_doc::component::tone_from_id(words(s, "tone"))
            .unwrap_or_else(|| series_tone(i, base));
        let paint = tone.color();
        let anchors: Vec<Pos2> = values(s)
            .iter()
            .enumerate()
            .map(|(j, v)| {
                stage.pt(
                    x0 + w * (j as f32 / nx),
                    y1 - (v / max_v.max(f32::EPSILON)) * h,
                )
            })
            .collect();
        if anchors.len() < 2 {
            continue;
        }
        let curve = sample_monotone(&anchors, 64);

        // Draw-in: the visible prefix of the curve grows with the clock.
        let progress = draw_fx.at(now, t0, i);
        let visible = ((curve.len() as f32 * progress).ceil() as usize).clamp(2, curve.len());
        let shown = &curve[..visible];

        // Area wash fades in with the line, gradient to the baseline.
        let wash = cl::alpha(paint, (26.0 * progress) as u8);
        painter.add(egui::Shape::mesh(area_fill(
            shown,
            stage.pt(0.0, y1).y,
            wash,
            egui::Color32::TRANSPARENT,
        )));
        painter.add(egui::Shape::mesh(polyline_stroke(
            shown,
            stage.len(6.0),
            paint,
        )));

        // End-of-line series label in the series paint.
        let mut target = Rect::from_points(&anchors).expand(stage.len(6.0));
        if let Some(end) = shown.last() {
            let name = painter.text(
                *end - egui::vec2(0.0, stage.len(14.0)),
                Align2::RIGHT_BOTTOM,
                words(s, "name"),
                cl::type_id(cl::TypeRole::Ui, stage.len(22.0)),
                paint,
            );
            target = target.union(name);
        }
        parts.push((item_id("series", i), target.intersect(stage.rect)));
    }
    parts
}

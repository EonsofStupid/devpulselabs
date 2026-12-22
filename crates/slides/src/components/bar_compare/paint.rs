//! The bars: solid pool colour with a gradient sheen on the upper band,
//! rising in with the ported stagger; each bar's value lands above it in
//! its own colour, and its label sits under the axis.

use crate::chart::stage::ChartStage;
use crate::chart::tone_cycle::series_tone;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use egui::{Align2, Rect};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stage = ChartStage::fit(body.rect);
    // Its smallest words would be under a pixel tall.
    if stage.len(12.0) < 1.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let bars = body.items("bars");
    let base = body.tone();
    let (x0, y0, x1, y1) = stage.plot();
    let w = x1 - x0;
    let h = y1 - y0;
    let mut parts = Vec::with_capacity(bars.len() + 1);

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
    if bars.is_empty() {
        return parts;
    }

    // Band scale, padding 0.35 (ported from scaleBand).
    let value_of = |bar: &serde_json::Value| {
        bar.get("value")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32
    };
    let n = bars.len() as f32;
    let step = w / n;
    let bw = step * (1.0 - 0.35);
    let max_v = bars.iter().map(value_of).fold(0.0f32, f32::max) * 1.15;

    // Baseline hairline.
    painter.line_segment(
        [stage.pt(x0, y1), stage.pt(x1, y1)],
        egui::Stroke::new(stage.len(2.0), stage.hairline()),
    );

    let rise_fx = cl::motion::CHART_RISE;
    body.repaint_while(rise_fx.in_flight(now, t0, bars.len()));
    for (i, bar) in bars.iter().enumerate() {
        let tone = dpl_doc::component::tone_from_id(words(bar, "tone"))
            .unwrap_or_else(|| series_tone(i, base));
        let paint = tone.color();
        let rise = rise_fx.at(now, t0, i);
        let full_h = (value_of(bar) / max_v.max(f32::EPSILON)) * h;
        let bar_h = full_h * rise;
        let bx = x0 + step * i as f32 + (step - bw) * 0.5;
        let rect = Rect::from_min_max(stage.pt(bx, y1 - bar_h), stage.pt(bx + bw, y1));
        let radius = stage.len(8.0) as u8;
        painter.rect_filled(rect, radius, paint);
        // The sheen: a lighter band over the top third — sprite depth.
        let ramp = cl::ramp(tone.hue_id()).expect("tone in pool");
        let lighter = ramp.steps[cl::STEP_500 - 2];
        let band = Rect::from_min_max(
            rect.min + egui::vec2(stage.len(1.0), stage.len(1.0)),
            egui::pos2(
                rect.max.x - stage.len(1.0),
                rect.min.y + rect.height() * 0.33,
            ),
        );
        if band.height() > 0.0 {
            // Top-lit quad fading to transparent.
            let mesh = dpl_vector::area_fill(
                &[band.left_top(), band.right_top()],
                band.max.y,
                cl::alpha(lighter, 90),
                egui::Color32::TRANSPARENT,
            );
            painter.add(egui::Shape::mesh(mesh));
        }
        // Value above the bar, in the bar's paint.
        let value = stage.display_text(
            painter,
            (bx + bw * 0.5, y1 - full_h * rise - 14.0),
            Align2::CENTER_BOTTOM,
            words(bar, "display"),
            30.0,
            paint,
        );
        // Label under the axis, mono uppercase.
        let label = stage.mono_label(
            painter,
            (bx + bw * 0.5, y1 + 20.0),
            Align2::CENTER_TOP,
            words(bar, "label"),
            17.0,
            cl::ink::MUTED,
        );
        // The bar's tap target is its full height, its value and its label.
        let full = Rect::from_min_max(stage.pt(bx, y1 - full_h), stage.pt(bx + bw, y1));
        parts.push((item_id("bars", i), full.union(value).union(label)));
    }
    parts
}

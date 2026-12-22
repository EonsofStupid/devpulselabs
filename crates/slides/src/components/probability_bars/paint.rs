//! The next-word odds: the prompt with its blank in the slide's colour,
//! then one row per prediction — the word, a bar grown in with the ported
//! stagger (the top one haloed), and its percent. On a small stage the rows
//! shrink together rather than drop off the bottom.

use crate::elements::eyebrow::tracked;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight::{self as cl, Fluid};
use egui::{Align2, Rect};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let full = body.rect;
    let fluid = Fluid::of(full);
    let (painter, now, t0) = (body.painter, body.now, body.t0);
    let predictions = body.items("predictions");
    let base = body.tone();

    let pad = fluid.sp_6();
    let area = full.shrink(pad);
    if area.width() < 8.0 || area.height() < 8.0 {
        // A stage too small to hold a chart (a tiny live card) shows none.
        return Vec::new();
    }
    let prompt_size = fluid.fs_h2();
    let mut parts = Vec::with_capacity(predictions.len() + 1);

    // The prompt, with the blank in the slide's tone.
    let mut cursor = area.min;
    let prompt = body.words("prompt");
    if !prompt.is_empty() {
        let mut halves = prompt.splitn(2, "___");
        let lead_words = halves.next().unwrap_or_default();
        let font = cl::type_id(cl::TypeRole::Mono, prompt_size);
        let lead = painter.layout_no_wrap(lead_words.to_owned(), font.clone(), cl::ink::STRONG);
        let lead_rect = Rect::from_min_size(cursor, lead.size());
        let lead_w = lead.size().x;
        painter.galley(cursor, lead, cl::ink::STRONG);
        let blank = painter.text(
            cursor + egui::vec2(lead_w, 0.0),
            Align2::LEFT_TOP,
            "___",
            font,
            base.color(),
        );
        parts.push(("prompt".to_owned(), lead_rect.union(blank).intersect(full)));
    }
    cursor.y += prompt_size + fluid.sp_5();

    // Rows: token · track+fill · pct.
    let pct_of = |p: &serde_json::Value| {
        p.get("pct")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32
    };
    let top = predictions.iter().map(pct_of).fold(1.0f32, f32::max);
    // Every row fits: on a small stage they shrink together.
    let n = predictions.len() as f32;
    let k = Body::fit(
        (area.max.y - cursor.y).max(0.0),
        fluid.sp_5() * n + fluid.sp_3() * (n - 1.0).max(0.0),
    );
    let row_h = fluid.sp_5() * k;
    let gap = fluid.sp_3() * k;
    if fluid.fs_eyebrow() * k < 1.0 {
        // No room left under the prompt for a readable row.
        return parts;
    }
    let token_w = fluid.sp_8() * 2.2;
    let pct_w = fluid.sp_8();
    let grow_fx = cl::motion::BAR_GROW;
    body.repaint_while(grow_fx.in_flight(now, t0, predictions.len()));
    for (i, p) in predictions.iter().enumerate() {
        let tone = dpl_doc::component::tone_from_id(words(p, "tone")).unwrap_or(base);
        let paint = tone.color();
        let y = cursor.y;
        let ink = if i == 0 {
            cl::ink::STRONG
        } else {
            cl::ink::MUTED
        };
        painter.text(
            egui::pos2(area.min.x + token_w, y + row_h * 0.5),
            Align2::RIGHT_CENTER,
            words(p, "token"),
            cl::type_id(cl::TypeRole::Mono, fluid.fs_body() * k),
            ink,
        );

        let track = Rect::from_min_max(
            egui::pos2(area.min.x + token_w + gap, y + row_h * 0.25),
            egui::pos2(area.max.x - pct_w - gap, y + row_h * 0.75),
        );
        let radius = track.height() * 0.5;
        // The wash track.
        painter.rect_filled(track, radius, cl::alpha(paint, 26));
        // The fill, grown in with the ported stagger.
        let pct = pct_of(p);
        let grow = grow_fx.at(now, t0, i);
        let frac = ((pct / top).max(0.015)) * grow;
        let fill = Rect::from_min_size(track.min, egui::vec2(track.width() * frac, track.height()));
        if i == 0 {
            // The halo: two crisp translucent rings around the top fill.
            for (grow_px, alpha) in [(3.0 * k, 40), (6.0 * k, 18)] {
                painter.rect_filled(
                    fill.expand(grow_px),
                    radius + grow_px,
                    cl::alpha(paint, alpha),
                );
            }
        }
        painter.rect_filled(fill, radius, paint);

        let pct_text = if pct < 1.0 {
            format!("{pct}%")
        } else {
            format!("{}%", pct.round() as i32)
        };
        painter.text(
            egui::pos2(area.max.x, y + row_h * 0.5),
            Align2::RIGHT_CENTER,
            tracked(&pct_text),
            cl::type_id(cl::TypeRole::Mono, fluid.fs_eyebrow() * k),
            cl::ink::MUTED,
        );
        let row = Rect::from_min_max(egui::pos2(area.min.x, y), egui::pos2(area.max.x, y + row_h));
        parts.push((item_id("predictions", i), row));
        cursor.y += row_h + gap;
    }
    parts
}

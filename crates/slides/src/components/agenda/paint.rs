//! The agenda's rows: a tone number chip, a title and a short line under
//! it, fading in one after another, then resting.

use crate::elements::eyebrow::tracked;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use egui::{Align2, Color32, FontId, Rect};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let items = body.items("items");
    let (fluid, painter, now, t0) = (&body.fluid, body.painter, body.now, body.t0);
    let fade = cl::motion::LAYER_FADE;
    body.repaint_while(fade.in_flight(now, t0, items.len()));
    if items.is_empty() {
        return Vec::new();
    }

    let n = items.len() as f32;
    let top = body.rect.min.y;
    let gap = fluid.sp_3();
    let row_h = ((body.rect.max.y - top) - gap * (n - 1.0)) / n;
    if row_h < 1.0 {
        // A stage too small to hold a row (a tiny live card) shows none.
        return Vec::new();
    }
    let radius = fluid.r_md() as u8;
    let tone = body.accent;
    // A row holds a title over a short line; on a small stage they shrink
    // together to the row.
    let k = Body::fit(row_h, fluid.fs_h4() * 2.6);

    let mut rows = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let alpha = fade.at(now, t0, i).clamp(0.0, 1.0);
        let y = top + (row_h + gap) * i as f32;
        let row = Rect::from_min_size(
            egui::pos2(body.rect.min.x, y),
            egui::vec2(body.rect.width(), row_h),
        );
        painter.rect_filled(row, radius, cl::surface::RAISED.gamma_multiply(alpha * 0.7));

        // The tone number chip on the left.
        let chip_w = row_h;
        let chip = Rect::from_min_size(row.min, egui::vec2(chip_w, row_h));
        painter.rect_filled(
            chip,
            radius,
            Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), (200.0 * alpha) as u8),
        );
        painter.text(
            chip.center(),
            Align2::CENTER_CENTER,
            format!("{:02}", i + 1),
            FontId::monospace(fluid.fs_h3().min(chip_w * 0.5)),
            cl::surface::WELL.gamma_multiply(alpha),
        );

        let tx = row.min.x + chip_w + fluid.sp_5() * k;
        painter.text(
            egui::pos2(tx, row.center().y - fluid.fs_body() * 0.75 * k),
            Align2::LEFT_TOP,
            words(item, "title"),
            FontId::proportional(fluid.fs_h4() * k),
            cl::ink::STRONG.gamma_multiply(alpha),
        );
        painter.text(
            egui::pos2(tx, row.center().y + fluid.fs_body() * 0.5 * k),
            Align2::LEFT_TOP,
            tracked(words(item, "sub")),
            FontId::monospace(fluid.fs_eyebrow() * k),
            cl::ink::MUTED.gamma_multiply(alpha),
        );
        rows.push((item_id("items", i), row));
    }
    rows
}

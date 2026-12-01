//! The feature cards: the first four items on a 2×2 board, each a glyph
//! badge (a short font-safe label, 1–2 characters), a title and a line,
//! fading in on a diagonal.

use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use egui::{Align2, Color32, FontId, Rect};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let items = body.items("features");
    let (fluid, painter, now, t0) = (&body.fluid, body.painter, body.now, body.t0);
    let fade = cl::motion::LAYER_FADE;
    body.repaint_while(fade.in_flight(now, t0, items.len()));

    let top = body.rect.min.y;
    let gap = fluid.sp_4();
    let cell_w = (body.rect.width() - gap) * 0.5;
    let cell_h = ((body.rect.max.y - top) - gap) * 0.5;
    if cell_w < 1.0 || cell_h < 1.0 {
        // A stage too small to hold a card (a tiny live card) shows none.
        return Vec::new();
    }
    let radius = fluid.r_lg() as u8;
    let tone = body.accent;
    // A card holds a badge, a title and a line; on a small stage they
    // shrink together to the card.
    let needed = fluid.sp_5() * 2.0
        + fluid.sp_6() * 2.0
        + fluid.sp_4()
        + fluid.fs_h4() * 1.3
        + fluid.fs_body() * 1.4;
    let k = Body::fit(cell_h, needed);

    let mut cells = Vec::with_capacity(items.len().min(4));
    for (i, feat) in items.iter().take(4).enumerate() {
        let (cx, cy) = (i % 2, i / 2);
        // Diagonal stagger: row+col index orders the fade.
        let order = cx + cy;
        let alpha = fade.at(now, t0, order).clamp(0.0, 1.0);
        let cell = Rect::from_min_size(
            egui::pos2(
                body.rect.min.x + (cell_w + gap) * cx as f32,
                top + (cell_h + gap) * cy as f32,
            ),
            egui::vec2(cell_w, cell_h),
        );
        painter.rect_filled(
            cell,
            radius,
            cl::surface::RAISED.gamma_multiply(alpha * 0.8),
        );
        painter.rect_stroke(
            cell,
            radius,
            egui::Stroke::new(1.0, cl::surface::HAIRLINE.gamma_multiply(alpha)),
            egui::StrokeKind::Inside,
        );
        cl::sheen(painter, cell);

        // The glyph badge.
        let badge_r = fluid.sp_6() * k;
        let bc = egui::pos2(
            cell.min.x + fluid.sp_5() * k + badge_r,
            cell.min.y + fluid.sp_5() * k + badge_r,
        );
        painter.circle_filled(
            bc,
            badge_r,
            Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), (200.0 * alpha) as u8),
        );
        painter.text(
            bc,
            Align2::CENTER_CENTER,
            words(feat, "glyph"),
            FontId::monospace(fluid.fs_h4() * k),
            cl::surface::WELL.gamma_multiply(alpha),
        );

        let tx = cell.min.x + fluid.sp_5() * k;
        let ty = bc.y + badge_r + fluid.sp_4() * k;
        painter.text(
            egui::pos2(tx, ty),
            Align2::LEFT_TOP,
            words(feat, "title"),
            FontId::proportional(fluid.fs_h4() * k),
            cl::ink::STRONG.gamma_multiply(alpha),
        );
        painter.text(
            egui::pos2(tx, ty + fluid.fs_h4() * 1.3 * k),
            Align2::LEFT_TOP,
            words(feat, "body"),
            FontId::proportional(fluid.fs_body() * k),
            cl::ink::MUTED.gamma_multiply(alpha),
        );
        cells.push((item_id("features", i), cell));
    }
    cells
}

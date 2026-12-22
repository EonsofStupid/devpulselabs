//! The reveal's rows: a ghost box holds each row's place until a tap opens
//! it, then it pops in on `reveal-pop` with its number, words and note; the
//! counter under them says how many are open (the machine, `state.rs`).

use super::state::State;
use crate::elements::eyebrow::tracked;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use egui::{Align2, Rect};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let (fluid, painter, now) = (&body.fluid, body.painter, body.now);
    let items = body.items("items");
    if items.is_empty() {
        return Vec::new();
    }
    let opened = body.state::<State>().revealed_at;
    let tone = body.tone().color();
    let pop = cl::motion::REVEAL_POP;

    let n = items.len() as f32;
    let gap = fluid.sp_3();
    let top = body.rect.min.y;
    let foot = fluid.fs_eyebrow() + fluid.sp_5();
    let row_h = ((body.rect.max.y - foot - top) - gap * (n - 1.0)) / n;
    if row_h < 1.0 {
        // A stage too small to hold a row (a tiny live card) shows none.
        return Vec::new();
    }
    let k = Body::fit(
        row_h,
        fluid.fs_h4() + fluid.fs_body_sm() + fluid.fs_body() * 1.3,
    );
    let radius = fluid.r_md() as u8;
    let mut animating = false;
    let mut parts = Vec::with_capacity(items.len() + 1);
    for (i, item) in items.iter().enumerate() {
        let y = top + (row_h + gap) * i as f32;
        let plate = Rect::from_min_size(
            egui::pos2(body.rect.min.x, y),
            egui::vec2(body.rect.width(), row_h),
        );
        match opened.get(i).copied() {
            Some(t0) => {
                let p = pop.at(now, t0, 0);
                if p < 1.0 {
                    animating = true;
                }
                // The pop: plate scales in around its center on the
                // spring (overshoot reads as the "lock" landing).
                let scaled = Rect::from_center_size(
                    plate.center(),
                    plate.size() * (0.9 + 0.1 * p).max(0.05),
                );
                painter.rect_filled(scaled, radius, cl::surface::RAISED);
                painter.rect_stroke(
                    scaled,
                    radius,
                    egui::Stroke::new(1.0, cl::surface::HAIRLINE),
                    egui::StrokeKind::Inside,
                );
                let alpha = p.clamp(0.0, 1.0);
                painter.text(
                    egui::pos2(scaled.min.x + fluid.sp_5() * k, scaled.center().y),
                    Align2::LEFT_CENTER,
                    format!("{:02}", i + 1),
                    cl::type_id(cl::TypeRole::Mono, fluid.fs_h3() * k),
                    tone.gamma_multiply(alpha),
                );
                let tx = scaled.min.x + (fluid.sp_5() + fluid.sp_8()) * k;
                painter.text(
                    egui::pos2(tx, scaled.center().y - fluid.fs_body() * 0.75 * k),
                    Align2::LEFT_TOP,
                    words(item, "text"),
                    cl::type_id(cl::TypeRole::Ui, fluid.fs_h4() * k),
                    cl::ink::STRONG.gamma_multiply(alpha),
                );
                painter.text(
                    egui::pos2(tx, scaled.center().y + fluid.fs_body() * 0.55 * k),
                    Align2::LEFT_TOP,
                    words(item, "sub"),
                    cl::type_id(cl::TypeRole::Ui, fluid.fs_body_sm() * k),
                    cl::ink::MUTED.gamma_multiply(alpha),
                );
            }
            None => {
                // The ghost: the box holds its place, says nothing.
                painter.rect_filled(plate, radius, cl::alpha(cl::surface::RAISED, 70));
            }
        }
        parts.push((item_id("items", i), plate));
    }
    body.repaint_while(animating);

    let shown = opened.len().min(items.len());
    let hint = body.words("hint");
    let counter = if shown >= items.len() || hint.is_empty() {
        format!("{} / {}", shown, items.len())
    } else {
        format!("{hint} · {shown} / {}", items.len())
    };
    let at = painter.text(
        egui::pos2(body.rect.center().x, body.rect.max.y),
        Align2::CENTER_BOTTOM,
        tracked(&counter),
        cl::type_id(cl::TypeRole::Mono, fluid.fs_eyebrow()),
        cl::ink::MUTED,
    );
    if !hint.is_empty() {
        parts.push(("hint".to_owned(), at));
    }
    parts
}

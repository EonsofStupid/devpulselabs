//! The checklist's rows: an empty box, or a tick in the slide's colour that
//! pops on `reward-pulse` and holds; the meter and count under them show
//! how far you are (the machine, `state.rs`).

use super::state::State;
use crate::elements::bar::bar;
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
    let checked = body.state::<State>().checked_at;
    let tone = body.tone();
    let pulse = cl::motion::REWARD_PULSE;

    let n = items.len() as f32;
    let top = body.rect.min.y;
    let foot = fluid.sp_4() + fluid.fs_eyebrow() + fluid.sp_5();
    let gap = fluid.sp_3();
    let row_h = ((body.rect.max.y - foot - top) - gap * (n - 1.0)) / n;
    if row_h < 1.0 {
        // A stage too small to hold a row (a tiny live card) shows none.
        return Vec::new();
    }
    let k = Body::fit(row_h, fluid.fs_h4() * 1.6);
    let radius = fluid.r_md() as u8;
    let mut animating = false;
    let mut rows = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let y = top + (row_h + gap) * i as f32;
        let row = Rect::from_min_size(
            egui::pos2(body.rect.min.x, y),
            egui::vec2(body.rect.width(), row_h),
        );
        let at = checked.get(i).copied();
        let filled = at.is_some();
        painter.rect_filled(
            row,
            radius,
            cl::surface::RAISED.gamma_multiply(if filled { 0.9 } else { 0.5 }),
        );
        // The box: empty hairline square, or a tone-filled tick.
        let box_side = row_h * 0.5;
        let bx = Rect::from_center_size(
            egui::pos2(
                row.min.x + fluid.sp_5() * k + box_side * 0.5,
                row.center().y,
            ),
            egui::vec2(box_side, box_side),
        );
        let sm = fluid.r_sm() as u8;
        if let Some(t0) = at {
            let p = pulse.at(now, t0, 0);
            if p < 1.0 {
                animating = true;
            }
            let pop = (0.6 + 0.4 * p).min(1.0);
            let filledbox = Rect::from_center_size(bx.center(), bx.size() * pop);
            painter.rect_filled(filledbox, sm, tone.color());
            // A font-safe check mark.
            painter.text(
                filledbox.center(),
                Align2::CENTER_CENTER,
                "x",
                cl::type_id(cl::TypeRole::Mono, box_side * 0.8),
                cl::surface::WELL,
            );
        } else {
            painter.rect_stroke(
                bx,
                sm,
                egui::Stroke::new(1.5, cl::surface::HAIRLINE),
                egui::StrokeKind::Inside,
            );
        }
        let tx = bx.max.x + fluid.sp_5() * k;
        let ink = if filled {
            cl::ink::MUTED
        } else {
            cl::ink::STRONG
        };
        painter.text(
            egui::pos2(tx, row.center().y),
            Align2::LEFT_CENTER,
            item.as_str().unwrap_or_else(|| words(item, "text")),
            cl::type_id(cl::TypeRole::Ui, fluid.fs_h4() * k),
            ink,
        );
        rows.push((item_id("items", i), row));
    }
    body.repaint_while(animating);

    // The progress meter + count.
    let done = checked.len().min(items.len());
    let meter = Rect::from_min_size(
        egui::pos2(
            body.rect.min.x,
            body.rect.max.y - fluid.fs_eyebrow() - fluid.sp_3(),
        ),
        egui::vec2(body.rect.width() * 0.6, fluid.sp_2()),
    );
    bar(painter, meter, done as f32 / n, tone, 1.0);
    painter.text(
        egui::pos2(body.rect.max.x, meter.center().y),
        Align2::RIGHT_CENTER,
        tracked(&format!("{done} / {}", items.len())),
        cl::type_id(cl::TypeRole::Mono, fluid.fs_eyebrow()),
        cl::ink::MUTED,
    );
    rows
}

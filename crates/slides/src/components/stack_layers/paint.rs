//! Two stacks side by side: each column a title and a tag over its layer
//! plates, landing bottom-up (the layer you own first, in the column's
//! colour); the right column lands a beat after the left.

use crate::elements::eyebrow::tracked;
use crate::motion::Beat;
use crate::render::body::{lines, words, Body};
use dpl_coldlight::{self as cl, Fluid, Tone};
use egui::{Align2, Rect};

/// The column slots, left to right.
const SIDES: [&str; 2] = ["left", "right"];

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let full = body.rect;
    let fluid = Fluid::of(full);
    let area = full.shrink(fluid.sp_6());
    let gutter = fluid.sp_6();
    let col_w = (area.width() - gutter) * 0.5;
    if col_w < 8.0 || area.height() < 8.0 {
        // A stage too small to hold a column (a tiny live card) shows none.
        return Vec::new();
    }
    let base = body.tone();
    let beat = Beat {
        now: body.now,
        t0: body.t0,
    };
    let mut parts = Vec::with_capacity(SIDES.len());
    let mut animating = false;
    for (i, slot) in SIDES.into_iter().enumerate() {
        let Some(side) = body.object(slot) else {
            continue;
        };
        let rect = Rect::from_min_size(
            egui::pos2(area.min.x + (col_w + gutter) * i as f32, area.min.y),
            egui::vec2(col_w, area.height()),
        );
        animating |= column(
            body.painter,
            &fluid,
            rect,
            side,
            base,
            beat.delayed(0.2 * i as f64),
        );
        parts.push((slot.to_owned(), rect));
    }
    body.repaint_while(animating);
    parts
}

/// One stack; true while a plate is still fading in.
fn column(
    painter: &egui::Painter,
    fluid: &Fluid,
    rect: Rect,
    col: &serde_json::Value,
    base: Tone,
    beat: Beat,
) -> bool {
    let tone = dpl_doc::component::tone_from_id(words(col, "tone")).unwrap_or(base);
    let layers = lines(col, "layers");
    let mut animating = false;

    // Header: title + sub eyebrow on a shared baseline.
    let title_size = fluid.fs_h3();
    painter.text(
        rect.min,
        Align2::LEFT_TOP,
        words(col, "title"),
        cl::type_id(cl::TypeRole::Ui, title_size),
        cl::ink::STRONG,
    );
    painter.text(
        egui::pos2(rect.max.x, rect.min.y + title_size * 0.75),
        Align2::RIGHT_BOTTOM,
        tracked(words(col, "sub")),
        cl::type_id(cl::TypeRole::Mono, fluid.fs_eyebrow()),
        cl::ink::MUTED,
    );

    // Layer plates fill the remaining height, gap sp_2.
    let top = rect.min.y + title_size + fluid.sp_3();
    let gap = fluid.sp_2();
    let n = layers.len() as f32;
    let plate_h = ((rect.max.y - top) - gap * (n - 1.0)) / n;
    if plate_h < 1.0 {
        return false;
    }
    let radius = fluid.r_md() as u8;
    for (i, layer) in layers.iter().enumerate() {
        // Bottom-up: the layer you own lands first.
        let fade = cl::motion::LAYER_FADE.at(beat.now, beat.t0, layers.len() - 1 - i);
        if fade < 1.0 {
            animating = true;
        }
        let y = top + (plate_h + gap) * i as f32;
        let plate =
            Rect::from_min_size(egui::pos2(rect.min.x, y), egui::vec2(rect.width(), plate_h));
        let owned = i == layers.len() - 1;
        let alpha = |a: u8| (a as f32 * fade) as u8;
        if owned {
            let c = tone.color();
            painter.rect_filled(plate, radius, cl::alpha(c, alpha(30)));
            painter.rect_stroke(
                plate,
                radius,
                egui::Stroke::new(1.0, cl::alpha(c, alpha(140))),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(plate, radius, cl::alpha(cl::surface::RAISED, alpha(255)));
            painter.rect_stroke(
                plate,
                radius,
                egui::Stroke::new(1.0, cl::alpha(cl::surface::HAIRLINE, alpha(255))),
                egui::StrokeKind::Inside,
            );
            // The faint top sheen every plate wears.
            let band = Rect::from_min_size(
                plate.min + egui::vec2(1.0, 1.0),
                egui::vec2(plate.width() - 2.0, (plate.height() * 0.4).min(10.0)),
            );
            painter.rect_filled(band, radius, cl::alpha(egui::Color32::WHITE, alpha(5)));
        }
        painter.text(
            plate.center(),
            Align2::CENTER_CENTER,
            layer,
            cl::type_id(cl::TypeRole::Ui, fluid.fs_body()),
            cl::alpha(cl::ink::STRONG, alpha(255)),
        );
    }
    animating
}

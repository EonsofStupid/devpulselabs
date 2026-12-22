//! The head-to-head: two contenders, each a name, a strength meter in its
//! own colour and its points, with a VS chip in the gutter. The columns
//! fade in and their meters grow, left then right.
//!
//! Every word stays inside its column: names and points wrap to the
//! column's width, and on a small stage the whole column shrinks together.

use crate::elements::bar::bar;
use crate::elements::eyebrow::tracked;
use crate::render::body::{lines, words, Body};
use dpl_coldlight::{self as cl, TypeRole};
use egui::{Align2, Color32, Galley, Rect};
use std::sync::Arc;

/// The column slots, left to right.
const SIDES: [&str; 2] = ["left", "right"];

/// One contender's words, laid out at one scale.
struct Laid {
    name: Arc<Galley>,
    points: Vec<Arc<Galley>>,
    /// Everything, top padding to bottom padding.
    height: f32,
}

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let (fluid, painter, now, t0) = (&body.fluid, body.painter, body.now, body.t0);
    let fade = cl::motion::LAYER_FADE;
    let grow = cl::motion::BAR_GROW;
    body.repaint_while(
        fade.in_flight(now, t0, SIDES.len()) || grow.in_flight(now, t0, SIDES.len()),
    );

    let gutter = fluid.sp_8().min(body.rect.width() * 0.08);
    let col_w = (body.rect.width() - gutter) * 0.5;
    let col_h = body.rect.height();
    if col_w < 1.0 || col_h < 1.0 {
        // A stage too small to hold a column (a tiny live card) shows none.
        return Vec::new();
    }
    let radius = fluid.r_lg() as u8;
    let top = body.rect.min.y;

    let mut columns = Vec::with_capacity(SIDES.len());
    let mut k_least: f32 = 1.0;
    for (i, slot) in SIDES.into_iter().enumerate() {
        let Some(side) = body.object(slot) else {
            continue;
        };
        let alpha = fade.at(now, t0, i).clamp(0.0, 1.0);
        let lay = |k: f32| lay(body, side, col_w, k, alpha);
        let full = lay(1.0);
        let k = Body::fit(col_h, full.height);
        let laid = if k < 1.0 { lay(k) } else { full };
        k_least = k_least.min(k);

        let tone = dpl_doc::component::tone_from_id(words(side, "tone"))
            .unwrap_or(cl::Tone::ALL[i % cl::Tone::ALL.len()]);
        let col = Rect::from_min_size(
            egui::pos2(body.rect.min.x + (col_w + gutter) * i as f32, top),
            egui::vec2(col_w, col_h),
        );
        painter.rect_filled(col, radius, cl::surface::RAISED.gamma_multiply(alpha * 0.8));
        painter.rect_stroke(
            col,
            radius,
            egui::Stroke::new(1.5, cl::alpha(tone.color(), (170.0 * alpha) as u8)),
            egui::StrokeKind::Inside,
        );
        cl::sheen(painter, col);

        let pad = fluid.sp_5() * k;
        let x = col.min.x + pad;
        let mut y = col.min.y + pad;
        let name_h = laid.name.size().y;
        painter.galley(egui::pos2(x, y), laid.name, Color32::WHITE);
        y += name_h + fluid.sp_4() * k;

        // The strength meter grows in on BAR_GROW.
        let score = side
            .get("score")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0) as f32;
        let g = grow.at(now, t0, i).clamp(0.0, 1.0);
        let meter = Rect::from_min_size(
            egui::pos2(x, y),
            egui::vec2((col_w - pad * 2.0).max(0.0), fluid.sp_3() * k),
        );
        bar(painter, meter, score * g, tone, alpha);

        y = meter.max.y + pad;
        for point in laid.points {
            let h = point.size().y;
            painter.galley(egui::pos2(x, y), point, Color32::WHITE);
            y += h + fluid.fs_body_lg() * 0.7 * k;
        }
        columns.push((slot.to_owned(), col));
    }

    // The VS chip, centered in the gutter.
    if columns.len() == SIDES.len() {
        let vs = egui::pos2(body.rect.center().x, top + col_h * 0.5);
        let r = (fluid.sp_6() * k_least).min(gutter * 0.75);
        painter.circle_filled(vs, r, cl::surface::WELL);
        painter.circle_stroke(vs, r, egui::Stroke::new(1.5, cl::surface::HAIRLINE));
        painter.text(
            vs,
            Align2::CENTER_CENTER,
            tracked("vs"),
            cl::type_id(TypeRole::Mono, fluid.fs_body() * k_least),
            cl::ink::MUTED,
        );
    }
    columns
}

/// One contender's words at scale `k`, wrapped to its inner width.
fn lay(body: &Body, side: &serde_json::Value, col_w: f32, k: f32, alpha: f32) -> Laid {
    let fluid = &body.fluid;
    let inner = col_w - fluid.sp_5() * k * 2.0;
    let name = body.wrap(
        words(side, "name"),
        TypeRole::Ui,
        fluid.fs_h3() * k,
        cl::ink::STRONG.gamma_multiply(alpha),
        inner,
    );
    let points: Vec<Arc<Galley>> = lines(side, "points")
        .into_iter()
        .map(|point| {
            body.wrap(
                &format!("— {point}"),
                TypeRole::Ui,
                fluid.fs_body_lg() * k,
                cl::ink::BASE.gamma_multiply(alpha),
                inner,
            )
        })
        .collect();
    let gap = fluid.fs_body_lg() * 0.7 * k;
    let height = fluid.sp_5() * k * 3.0
        + name.size().y
        + fluid.sp_4() * k
        + fluid.sp_3() * k
        + points.iter().map(|point| point.size().y).sum::<f32>()
        + gap * points.len().saturating_sub(1) as f32;
    Laid {
        name,
        points,
        height,
    }
}

//! The two columns: left is then (the hype), right is now (the truth).
//! They fade in left, then right; the highlighted column (the `accent`
//! axis) wears a ring and a tag in the card's colour.
//!
//! Every word stays inside its column: lines wrap to the column's width,
//! the tag drops under the label when they can't share a row, and on a
//! small stage the whole column shrinks together.

use crate::elements::eyebrow::tracked;
use crate::render::body::{lines, words, Body};
use dpl_coldlight::{self as cl, TypeRole};
use egui::{Align2, Color32, Galley, Rect};
use std::sync::Arc;

/// The column slots, left to right.
const SIDES: [&str; 2] = ["left", "right"];

/// One column's words, laid out at one scale.
struct Laid {
    label: Arc<Galley>,
    sub: Arc<Galley>,
    /// The tag sits under the label: the two don't fit on one row.
    sub_below: bool,
    lines: Vec<Arc<Galley>>,
    /// Everything, top padding to bottom padding.
    height: f32,
}

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let (fluid, painter, now, t0) = (&body.fluid, body.painter, body.now, body.t0);
    let fade = cl::motion::LAYER_FADE;
    body.repaint_while(fade.in_flight(now, t0, SIDES.len()));

    let gutter = fluid.sp_5().min(body.rect.width() * 0.04);
    let col_w = (body.rect.width() - gutter) * 0.5;
    let col_h = body.rect.height();
    if col_w < 1.0 || col_h < 1.0 {
        // A stage too small to hold a column (a tiny live card) shows none.
        return Vec::new();
    }
    let radius = fluid.r_lg() as u8;
    let accent = body.axis("accent");
    let tone = body.accent;

    let mut columns = Vec::with_capacity(SIDES.len());
    for (i, slot) in SIDES.into_iter().enumerate() {
        let Some(side) = body.object(slot) else {
            continue;
        };
        let alpha = fade.at(now, t0, i).clamp(0.0, 1.0);
        let lit = lights(accent, i);
        let tag = if lit { tone } else { cl::ink::MUTED }.gamma_multiply(alpha);
        let lay = |k: f32| lay(body, side, col_w, k, alpha, tag);
        let full = lay(1.0);
        let k = Body::fit(col_h, full.height);
        let laid = if k < 1.0 { lay(k) } else { full };

        let col = Rect::from_min_size(
            egui::pos2(
                body.rect.min.x + (col_w + gutter) * i as f32,
                body.rect.min.y,
            ),
            egui::vec2(col_w, col_h),
        );
        painter.rect_filled(col, radius, cl::surface::RAISED.gamma_multiply(alpha * 0.8));
        let edge = if lit {
            cl::alpha(tone, (170.0 * alpha) as u8)
        } else {
            cl::surface::HAIRLINE.gamma_multiply(alpha)
        };
        painter.rect_stroke(
            col,
            radius,
            egui::Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        cl::sheen(painter, col);

        let pad = fluid.sp_5() * k;
        let x = col.min.x + pad;
        let mut y = col.min.y + fluid.sp_4() * k;
        let label_h = laid.label.size().y;
        painter.galley(egui::pos2(x, y), laid.label, Color32::WHITE);
        if laid.sub_below {
            y += label_h + fluid.sp_2() * k;
            painter.galley(egui::pos2(x, y), laid.sub.clone(), tag);
            y += laid.sub.size().y;
        } else {
            let at = Align2::RIGHT_CENTER.anchor_size(
                egui::pos2(col.max.x - pad, y + label_h * 0.5),
                laid.sub.size(),
            );
            painter.galley(at.min, laid.sub, tag);
            y += label_h;
        }
        y += fluid.sp_5() * k;
        for line in laid.lines {
            let h = line.size().y;
            painter.galley(egui::pos2(x, y), line, Color32::WHITE);
            y += h + fluid.fs_body_lg() * 0.7 * k;
        }
        columns.push((slot.to_owned(), col));
    }
    columns
}

/// One column's words at scale `k`, wrapped to its inner width.
fn lay(
    body: &Body,
    side: &serde_json::Value,
    col_w: f32,
    k: f32,
    alpha: f32,
    tag: Color32,
) -> Laid {
    let fluid = &body.fluid;
    let inner = col_w - fluid.sp_5() * k * 2.0;
    let label = body.wrap(
        words(side, "label"),
        TypeRole::Ui,
        fluid.fs_h3() * k,
        cl::ink::STRONG.gamma_multiply(alpha),
        inner,
    );
    let sub = body.wrap(
        &tracked(words(side, "sub")),
        TypeRole::Mono,
        fluid.fs_eyebrow() * k,
        tag,
        inner,
    );
    let sub_below = label.size().x + fluid.sp_4() * k + sub.size().x > inner;
    let lines: Vec<Arc<Galley>> = lines(side, "body")
        .into_iter()
        .map(|line| {
            body.wrap(
                line,
                TypeRole::Ui,
                fluid.fs_body_lg() * k,
                cl::ink::BASE.gamma_multiply(alpha),
                inner,
            )
        })
        .collect();
    let gap = fluid.fs_body_lg() * 0.7 * k;
    let height = fluid.sp_4() * k * 2.0
        + label.size().y
        + if sub_below {
            fluid.sp_2() * k + sub.size().y
        } else {
            0.0
        }
        + fluid.sp_5() * k
        + lines.iter().map(|line| line.size().y).sum::<f32>()
        + gap * lines.len().saturating_sub(1) as f32;
    Laid {
        label,
        sub,
        sub_below,
        lines,
        height,
    }
}

/// Whether column `index` (0 is the left) wears the highlight, for the
/// `accent` axis's option.
fn lights(accent: &str, index: usize) -> bool {
    matches!(
        (accent, index),
        ("left" | "both", 0) | ("right" | "both", 1)
    )
}

#[cfg(test)]
mod tests {
    use super::lights;

    #[test]
    fn the_accent_axis_lights_its_columns() {
        assert!(lights("right", 1) && !lights("right", 0));
        assert!(lights("left", 0) && !lights("left", 1));
        assert!(lights("both", 0) && lights("both", 1));
        assert!(!lights("neither", 0) && !lights("neither", 1));
    }
}

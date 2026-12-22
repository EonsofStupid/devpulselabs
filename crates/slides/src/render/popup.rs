//! The pop-up (R323 part 5): a block an `open` step put over the slide — a
//! scrim over the stage, a card holding the block as the subject (a video
//! playing, a picture whole, words large), and a close mark. Painted last,
//! so it sits over everything; it says where its card and close mark
//! landed, so the show knows a tap on the close mark or outside the card
//! closes it.

use super::refs::{family_of, size_of};
use super::PopupMap;
use crate::elements::media::subject;
use crate::live::Live;
use dpl_coldlight::{self as cl, Fluid};
use egui::{Color32, Rect, Stroke, StrokeKind, Ui};

/// The share of the stage the card takes, each way.
const CARD: f32 = 0.72;

/// Paint `block` as the pop-up over `stage`, moving in by its open effect.
pub(super) fn paint(
    ui: &mut Ui,
    stage: Rect,
    block: &dpl_doc::Block,
    fluid: Fluid,
    accent: Color32,
    live: &Live,
    now: f64,
) -> PopupMap {
    let m = live.popup_motion(now);
    let alpha = m.alpha.clamp(0.0, 1.0);
    let painter = ui.painter_at(stage);
    painter.rect_filled(
        stage,
        0.0,
        cl::alpha(cl::surface::WELL, (200.0 * alpha) as u8),
    );

    let lift = fluid.sp_5() * m.offset.y;
    let card = Rect::from_center_size(
        stage.center() + egui::vec2(0.0, lift),
        stage.size() * CARD * m.scale.max(0.05),
    );
    let radius = fluid.r_lg();
    painter.rect_filled(card, radius, cl::surface::RAISED.gamma_multiply(alpha));
    painter.rect_stroke(
        card,
        radius,
        Stroke::new(1.5, accent.gamma_multiply(alpha)),
        StrokeKind::Inside,
    );

    let inner = card.shrink(fluid.sp_6());
    match block {
        dpl_doc::Block::Media {
            show, src, poster, ..
        } => {
            subject(
                ui,
                inner,
                show,
                src,
                poster.as_deref(),
                live.clip(block.id()),
                alpha,
            );
        }
        _ => words(&painter, inner, block, fluid, accent, alpha),
    }

    // The close mark: a ring with a cross, drawn (never a glyph a font may
    // lack), sitting on the card's top-right corner so it never covers what
    // the card shows.
    let r = fluid.sp_5();
    let close = Rect::from_center_size(card.right_top(), egui::vec2(r * 2.0, r * 2.0));
    let ink = cl::ink::STRONG.gamma_multiply(alpha);
    painter.circle_filled(
        close.center(),
        r,
        cl::surface::OVERLAY.gamma_multiply(alpha),
    );
    painter.circle_stroke(close.center(), r, Stroke::new(1.0, cl::surface::HAIRLINE));
    let arm = r * 0.42;
    let c = close.center();
    let stroke = Stroke::new(2.0, ink);
    painter.line_segment(
        [c + egui::vec2(-arm, -arm), c + egui::vec2(arm, arm)],
        stroke,
    );
    painter.line_segment(
        [c + egui::vec2(-arm, arm), c + egui::vec2(arm, -arm)],
        stroke,
    );

    if live.moving(now) {
        ui.ctx().request_repaint();
    }
    PopupMap {
        block: block.id().to_owned(),
        card,
        close,
    }
}

/// A line, a quote or a list, large and centred in the card, in the line's
/// own font and ink.
fn words(
    painter: &egui::Painter,
    room: Rect,
    block: &dpl_doc::Block,
    fluid: Fluid,
    accent: Color32,
    alpha: f32,
) {
    let (text, font, ink, size) = match block.words() {
        Some(words) => (
            words.text.to_owned(),
            words.font.unwrap_or(""),
            words.ink.unwrap_or("strong"),
            words.size,
        ),
        // A list opens as its lines, one under the other.
        None => (list_lines(block), "", "strong", None),
    };
    // At least a heading's size: the pop-up is where it is read.
    let px = size
        .and_then(|size| size_of(&fluid, size))
        .unwrap_or_else(|| fluid.fs_h2())
        .max(fluid.fs_h2());
    let color = cl::ink::named(ink, accent).gamma_multiply(alpha);
    let mut job = egui::text::LayoutJob::simple(
        text,
        egui::FontId::new(px, family_of(font)),
        color,
        room.width(),
    );
    job.halign = egui::Align::Center;
    let galley = painter.layout_job(job);
    let y = room.center().y - galley.size().y * 0.5;
    painter.galley(
        egui::pos2(room.center().x, y.max(room.min.y)),
        galley,
        color,
    );
}

/// The words of a list block's items, one per line: each item's own words,
/// or its `text` field.
fn list_lines(block: &dpl_doc::Block) -> String {
    let dpl_doc::Block::Data { value, .. } = block else {
        return String::new();
    };
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.as_str()
                        .or_else(|| item.get("text").and_then(|t| t.as_str()))
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

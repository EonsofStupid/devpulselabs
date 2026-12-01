//! The timeline's line and stops: the baseline draws left to right through
//! the middle of the room under the heading, each dot pops once the line
//! reaches it, and the labels alternate above and below.

use crate::elements::eyebrow::tracked;
use crate::render::body::{item_id, words, Body};
use dpl_coldlight as cl;
use egui::{Color32, FontId, Pos2, Rect, Stroke};

pub fn paint(body: &Body) -> Vec<(String, Rect)> {
    let stops = body.items("stops");
    let (fluid, painter, now, t0) = (&body.fluid, body.painter, body.now, body.t0);
    let draw = cl::motion::CHART_DRAW;
    let pop = cl::motion::REVEAL_POP;
    let n = stops.len();
    body.repaint_while(draw.in_flight(now, t0, 1) || pop.in_flight(now, t0, n));

    let tone = body.accent;
    let axis_y = body.rect.center().y;
    let x0 = body.rect.min.x + fluid.sp_6();
    let x1 = body.rect.max.x - fluid.sp_6();
    let span = x1 - x0;
    if span < 1.0 {
        // A stage too narrow for the line (a tiny live card) shows none.
        return Vec::new();
    }
    // Each side of the line holds a date over up to two lines of words; on
    // a small stage they shrink together to half the room.
    let k = Body::fit(
        body.rect.height() * 0.5,
        fluid.sp_5() + fluid.fs_eyebrow() + fluid.sp_1() + fluid.fs_body() * 2.6,
    );

    // The baseline draws left→right.
    let d = draw.at(now, t0, 0).clamp(0.0, 1.0);
    painter.line_segment(
        [Pos2::new(x0, axis_y), Pos2::new(x0 + span * d, axis_y)],
        Stroke::new(2.0, cl::surface::HAIRLINE),
    );

    let mut placed = Vec::with_capacity(n);
    for (i, stop) in stops.iter().enumerate() {
        let fx = if n > 1 {
            i as f32 / (n as f32 - 1.0)
        } else {
            0.5
        };
        let cx = x0 + span * fx;
        // The dot pops only after the line has reached it.
        let reached = d >= fx - 0.001;
        let p = if reached {
            pop.at(now, t0, i).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let r = fluid.sp_2() * (0.4 + 0.6 * p);
        painter.circle_filled(
            Pos2::new(cx, axis_y),
            r,
            Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), (255.0 * p) as u8),
        );

        // Labels alternate above / below the axis.
        let above = i % 2 == 0;
        let ly = if above {
            axis_y - fluid.sp_5() * k
        } else {
            axis_y + fluid.sp_5() * k
        };
        // Each label centres on its dot, pulled in at the ends so the first
        // and last stops' words never leave the stage.
        let left_of = |w: f32| {
            (cx - w * 0.5).clamp(body.rect.min.x, (body.rect.max.x - w).max(body.rect.min.x))
        };
        let date = painter.layout_no_wrap(
            tracked(words(stop, "when")),
            FontId::monospace(fluid.fs_eyebrow() * k),
            tone.gamma_multiply(p),
        );
        let when_at = Pos2::new(
            left_of(date.size().x),
            if above { ly - date.size().y } else { ly },
        );
        let when = Rect::from_min_size(when_at, date.size());
        painter.galley(when_at, date, tone);
        let wy = if above {
            ly - (fluid.fs_eyebrow() + fluid.sp_1()) * k
        } else {
            ly + (fluid.fs_eyebrow() + fluid.sp_1()) * k
        };
        let galley = painter.layout(
            words(stop, "what").to_owned(),
            FontId::proportional(fluid.fs_body() * k),
            cl::ink::BASE.gamma_multiply(p),
            span / n as f32 * 0.9,
        );
        let what_at = Pos2::new(
            left_of(galley.size().x),
            if above { wy - galley.size().y } else { wy },
        );
        let what = Rect::from_min_size(what_at, galley.size());
        painter.galley(what_at, galley, cl::ink::BASE);
        // The stop is its dot, its date and its words: one tap target.
        let dot = Rect::from_center_size(Pos2::new(cx, axis_y), egui::vec2(r * 2.0, r * 2.0));
        placed.push((item_id("stops", i), dot.union(when).union(what)));
    }
    placed
}

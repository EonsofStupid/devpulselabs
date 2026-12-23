//! Pictures (R326): one picture at a time, fit to its room, with the others
//! as thumbnails under it. Scroll or pinch zooms about the pointer, a drag
//! moves the picture, and **Fit** shows all of it again. A click (never a
//! drag) pins a numbered note on the spot, kept as fractions of the picture,
//! so zoom, moving and the window's size never move it. The notes list under
//! the picture holds each note's words.
//!
//! "Small first, full size on click" is one pattern for every place that
//! shows pictures (operator, 2026-12-22). The approval card (`dpl-dev-fold`)
//! is its first caller. Loading is the caller's: a [`Picture`] is a texture
//! and its size, or the reason it could not be read.

use crate::{ink, surface, tip, Fluid, Tone};
use dpl_grant::fold::{PictureNote, MAX_PICTURE_NOTES};
use egui::{Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

/// The closest a picture zooms in, as a multiple of fit.
pub const MAX_ZOOM: f32 = 16.0;
/// How far one point of wheel scroll zooms: a wheel notch is about 1.16×.
const WHEEL: f32 = 0.003;

/// One picture to show.
pub struct Picture {
    /// What the operator reads it as: its file name.
    pub label: String,
    /// Its texture and its size in pixels, or why it could not be read.
    pub image: Result<(egui::TextureHandle, Vec2), String>,
}

/// The viewer's own state between frames.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureView {
    /// Which picture shows, by its place in the list.
    pub shown: usize,
    /// 1 is fit to the room.
    zoom: f32,
    /// The picture's centre, offset from the room's, in points.
    pan: Vec2,
    /// A note just pinned: its words field takes the keyboard.
    focus: Option<usize>,
}

impl Default for PictureView {
    fn default() -> Self {
        Self {
            shown: 0,
            zoom: 1.0,
            pan: Vec2::ZERO,
            focus: None,
        }
    }
}

impl PictureView {
    /// Show picture `index`, all of it.
    fn show(&mut self, index: usize) {
        self.shown = index;
        self.fit();
    }

    fn fit(&mut self) {
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }
}

/// Where a picture of `size` pixels lands in `room` at `zoom` (1 is fit)
/// and `pan`.
pub fn placed(room: Rect, size: Vec2, zoom: f32, pan: Vec2) -> Rect {
    let fit = if size.x > 0.0 && size.y > 0.0 {
        (room.width() / size.x).min(room.height() / size.y)
    } else {
        0.0
    };
    Rect::from_center_size(room.center() + pan, size * fit * zoom)
}

/// The spot under `at` as fractions of the picture painted at `rect`, 0 to
/// 1 across and down, when `at` is on it.
pub fn fraction_at(rect: Rect, at: Pos2) -> Option<(f32, f32)> {
    if !rect.contains(at) || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    Some((
        (at.x - rect.min.x) / rect.width(),
        (at.y - rect.min.y) / rect.height(),
    ))
}

/// The point at fractions `x` and `y` of the picture painted at `rect`.
pub fn point_at(rect: Rect, x: f32, y: f32) -> Pos2 {
    egui::pos2(
        rect.min.x + rect.width() * x,
        rect.min.y + rect.height() * y,
    )
}

/// Keeps a picture painted `shown` large over its room: centred on an axis
/// where it fits, and where it does not, never pulled so far that room
/// shows past its edge.
pub fn clamp_pan(room: Rect, shown: Vec2, pan: Vec2) -> Vec2 {
    let slack = ((shown - room.size()) * 0.5).max(Vec2::ZERO);
    Vec2::new(
        pan.x.clamp(-slack.x, slack.x),
        pan.y.clamp(-slack.y, slack.y),
    )
}

/// The zoom and pan after zooming by `factor` about `at`: the spot under
/// the pointer stays under it.
pub fn zoom_about(
    room: Rect,
    size: Vec2,
    zoom: f32,
    pan: Vec2,
    at: Pos2,
    factor: f32,
) -> (f32, Vec2) {
    let next = (zoom * factor).clamp(1.0, MAX_ZOOM);
    let before = placed(room, size, zoom, pan);
    if before.width() <= 0.0 || before.height() <= 0.0 {
        return (next, pan);
    }
    let spot = Vec2::new(
        (at.x - before.min.x) / before.width(),
        (at.y - before.min.y) / before.height(),
    );
    let after = before.size() * (next / zoom);
    let centre = at - (spot - Vec2::splat(0.5)) * after;
    (next, clamp_pan(room, after, centre - room.center()))
}

/// Paints `pictures` into the room `ui` has, with `notes` pinned on them.
/// The caller keeps `view` and `notes` between frames.
pub fn pictures(
    ui: &mut Ui,
    pictures: &[Picture],
    view: &mut PictureView,
    notes: &mut Vec<PictureNote>,
) {
    let Some(last) = pictures.len().checked_sub(1) else {
        return;
    };
    view.shown = view.shown.min(last);
    let fluid = Fluid::of(ui.ctx().content_rect());
    let gap = fluid.sp_3();
    let picture = &pictures[view.shown];

    toolbar(ui, picture, view, notes.len(), fluid);
    ui.add_space(fluid.sp_2());

    let thumbs_h = if pictures.len() > 1 {
        fluid.tap_min() * 1.6 + gap
    } else {
        0.0
    };
    let rows = notes.len().clamp(1, 4) as f32;
    let notes_h = (fluid.tap_min() + fluid.sp_1()) * rows + gap;
    let stage_h = (ui.available_height() - thumbs_h - notes_h).max(fluid.tap_min() * 3.0);
    let (room, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), stage_h),
        Sense::click_and_drag(),
    );
    stage(ui, room, &response, picture, view, notes, fluid);
    tip(
        response,
        "Scroll to zoom, drag to move it, click to pin a note on the spot",
    );

    if pictures.len() > 1 {
        ui.add_space(gap);
        thumbnails(ui, pictures, view, notes, fluid);
    }
    ui.add_space(gap);
    notes_list(ui, pictures, view, notes, fluid);
}

/// The shown picture's name, how close it is, and **Fit**.
fn toolbar(ui: &mut Ui, picture: &Picture, view: &mut PictureView, notes: usize, fluid: Fluid) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&picture.label)
                .size(fluid.fs_body_sm())
                .color(ink::BASE),
        );
        if notes > 0 {
            let words = if notes == 1 { "note" } else { "notes" };
            ui.label(
                RichText::new(format!("· {notes} {words}"))
                    .size(fluid.fs_body_sm())
                    .color(ink::MUTED),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let fitted = view.zoom <= 1.0 && view.pan == Vec2::ZERO;
            let fit = ui.add_enabled(!fitted, egui::Button::new("Fit"));
            if tip(fit, "Show the whole picture again").clicked() {
                view.fit();
            }
            ui.label(
                RichText::new(format!("{:.0}%", view.zoom * 100.0))
                    .monospace()
                    .size(fluid.fs_eyebrow())
                    .color(ink::MUTED),
            );
        });
    });
}

/// The picture itself: zoom, move, and a click that pins a note.
fn stage(
    ui: &Ui,
    room: Rect,
    response: &egui::Response,
    picture: &Picture,
    view: &mut PictureView,
    notes: &mut Vec<PictureNote>,
    fluid: Fluid,
) {
    let painter = ui.painter_at(room);
    painter.rect_filled(room, fluid.r_md() as u8, surface::WELL);
    let (texture, size) = match &picture.image {
        Ok((texture, size)) => (texture, *size),
        Err(reason) => {
            let galley = painter.layout(
                format!("{} could not be shown:\n{reason}", picture.label),
                egui::FontId::proportional(fluid.fs_body()),
                Tone::Coral.color(),
                room.width() - fluid.sp_5() * 2.0,
            );
            let at = room.center() - galley.size() * 0.5;
            painter.galley(at, galley, Tone::Coral.color());
            return;
        }
    };

    if response.hovered() {
        let (scroll, pinch, pointer) = ui.input(|input| {
            (
                input.smooth_scroll_delta.y + input.smooth_scroll_delta.x,
                input.zoom_delta(),
                input.pointer.hover_pos(),
            )
        });
        let factor = (scroll * WHEEL).exp() * pinch;
        if let Some(at) = pointer.filter(|_| (factor - 1.0).abs() > 1e-4) {
            (view.zoom, view.pan) = zoom_about(room, size, view.zoom, view.pan, at, factor);
        }
    }
    if response.dragged() {
        view.pan += response.drag_delta();
    }
    let shown = placed(room, size, view.zoom, view.pan).size();
    view.pan = clamp_pan(room, shown, view.pan);
    let rect = placed(room, size, view.zoom, view.pan);
    let whole = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
    painter.image(texture.id(), rect, whole, Color32::WHITE);

    if response.clicked() && notes.len() < MAX_PICTURE_NOTES {
        let spot = response
            .interact_pointer_pos()
            .and_then(|at| fraction_at(rect, at));
        if let Some((x, y)) = spot {
            notes.push(PictureNote {
                picture: view.shown,
                x,
                y,
                text: String::new(),
            });
            view.focus = Some(notes.len() - 1);
        }
    }

    for (index, note) in notes.iter().enumerate() {
        if note.picture == view.shown {
            pin(&painter, point_at(rect, note.x, note.y), index + 1, fluid);
        }
    }
    if view.zoom > 1.0 {
        ui.ctx().request_repaint();
    }
}

/// A numbered pin: an amber disc with a dark ring, so it reads on any
/// picture.
fn pin(painter: &egui::Painter, at: Pos2, number: usize, fluid: Fluid) {
    let radius = fluid.sp_3();
    painter.circle_filled(at, radius, Tone::Amber.color());
    painter.circle_stroke(at, radius, Stroke::new(2.0, surface::BASE));
    painter.text(
        at,
        Align2::CENTER_CENTER,
        number.to_string(),
        egui::FontId::monospace(radius * 1.1),
        surface::BASE,
    );
}

/// The other pictures, small: a tap shows one.
fn thumbnails(
    ui: &mut Ui,
    pictures: &[Picture],
    view: &mut PictureView,
    notes: &[PictureNote],
    fluid: Fluid,
) {
    let side = fluid.tap_min() * 1.6;
    ui.horizontal(|ui| {
        for (index, picture) in pictures.iter().enumerate() {
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(side * 1.5, side), Sense::click());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, fluid.r_sm() as u8, surface::RAISED);
            if let Ok((texture, size)) = &picture.image {
                let inner = placed(rect.shrink(fluid.sp_1()), *size, 1.0, Vec2::ZERO);
                let whole = Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0));
                painter.image(texture.id(), inner, whole, Color32::WHITE);
            }
            let edge = if index == view.shown {
                Stroke::new(2.0, Tone::Cyan.color())
            } else {
                Stroke::new(1.0, surface::HAIRLINE)
            };
            painter.rect_stroke(rect, fluid.r_sm() as u8, edge, egui::StrokeKind::Inside);
            let count = notes.iter().filter(|note| note.picture == index).count();
            if count > 0 {
                pin(
                    &painter,
                    rect.right_top() + egui::vec2(-fluid.sp_3(), fluid.sp_3()),
                    count,
                    fluid,
                );
            }
            let words = format!("Show {}", picture.label);
            if tip(response, &words).clicked() {
                view.show(index);
            }
        }
    });
}

/// Each note's number, its picture, its words and **Remove**.
fn notes_list(
    ui: &mut Ui,
    pictures: &[Picture],
    view: &mut PictureView,
    notes: &mut Vec<PictureNote>,
    fluid: Fluid,
) {
    if notes.is_empty() {
        ui.label(
            RichText::new("Click the picture to pin a note on the spot.")
                .size(fluid.fs_body_sm())
                .color(ink::MUTED),
        );
        return;
    }
    let mut remove = None;
    let rows = notes.len().min(4) as f32;
    egui::ScrollArea::vertical()
        .id_salt("cl.pictures.notes")
        .max_height((fluid.tap_min() + fluid.sp_1()) * rows)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (index, note) in notes.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let number = ui.add(
                        egui::Button::new(
                            RichText::new((index + 1).to_string())
                                .monospace()
                                .strong()
                                .color(Tone::Amber.color()),
                        )
                        .min_size(egui::vec2(fluid.tap_min(), fluid.tap_min() * 0.8)),
                    );
                    if tip(number, "Show the picture this note is on").clicked() {
                        view.show(note.picture);
                    }
                    if pictures.len() > 1 {
                        let on = pictures.get(note.picture).map_or("", |p| p.label.as_str());
                        ui.label(
                            RichText::new(format!("on {on}"))
                                .size(fluid.fs_eyebrow())
                                .color(ink::MUTED),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if tip(ui.button("Remove"), "Take this note away").clicked() {
                            remove = Some(index);
                        }
                        let words = ui.add(
                            egui::TextEdit::singleline(&mut note.text)
                                .hint_text("What should change here?")
                                .desired_width(ui.available_width()),
                        );
                        if view.focus == Some(index) {
                            words.request_focus();
                            view.focus = None;
                        }
                    });
                });
            }
        });
    if let Some(index) = remove {
        notes.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Rect {
        Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 400.0))
    }

    #[test]
    fn a_picture_fits_its_room_and_keeps_its_shape() {
        // 2400 × 1390 into 800 × 400: the height binds.
        let rect = placed(room(), egui::vec2(2400.0, 1390.0), 1.0, Vec2::ZERO);
        assert!((rect.height() - 400.0).abs() < 0.01);
        assert!((rect.width() / rect.height() - 2400.0 / 1390.0).abs() < 0.001);
        assert!((rect.center() - room().center()).length() < 0.01);
    }

    #[test]
    fn a_spot_round_trips_through_fractions() {
        let rect = placed(
            room(),
            egui::vec2(1000.0, 500.0),
            3.0,
            egui::vec2(40.0, -20.0),
        );
        let (x, y) = (0.25, 0.8);
        let at = point_at(rect, x, y);
        let back = fraction_at(rect, at).expect("the spot is on the picture");
        assert!((back.0 - x).abs() < 1e-5 && (back.1 - y).abs() < 1e-5);
        assert_eq!(fraction_at(rect, rect.min - egui::vec2(1.0, 1.0)), None);
    }

    #[test]
    fn zooming_keeps_the_spot_under_the_pointer() {
        let size = egui::vec2(1000.0, 500.0);
        let at = egui::pos2(300.0, 200.0);
        let before = placed(room(), size, 1.0, Vec2::ZERO);
        let spot = fraction_at(before, at).expect("on the picture");
        let (zoom, pan) = zoom_about(room(), size, 1.0, Vec2::ZERO, at, 2.5);
        assert!((zoom - 2.5).abs() < 1e-5);
        let after = placed(room(), size, zoom, pan);
        let again = fraction_at(after, at).expect("still on the picture");
        assert!((again.0 - spot.0).abs() < 1e-4 && (again.1 - spot.1).abs() < 1e-4);
    }

    #[test]
    fn zoom_stays_between_fit_and_its_closest() {
        let size = egui::vec2(1000.0, 500.0);
        let at = room().center();
        assert_eq!(zoom_about(room(), size, 1.0, Vec2::ZERO, at, 0.2).0, 1.0);
        assert_eq!(
            zoom_about(room(), size, 8.0, Vec2::ZERO, at, 10.0).0,
            MAX_ZOOM
        );
    }

    #[test]
    fn a_fitted_picture_cannot_be_dragged_off_and_a_zoomed_one_stays_over_its_room() {
        let size = egui::vec2(1000.0, 500.0);
        let fitted = placed(room(), size, 1.0, Vec2::ZERO).size();
        assert_eq!(
            clamp_pan(room(), fitted, egui::vec2(300.0, 300.0)),
            Vec2::ZERO
        );
        let zoomed = placed(room(), size, 4.0, Vec2::ZERO).size();
        let pan = clamp_pan(room(), zoomed, egui::vec2(9_000.0, -9_000.0));
        let rect = Rect::from_center_size(room().center() + pan, zoomed);
        assert!(
            rect.contains_rect(room()),
            "the room never shows past an edge"
        );
    }

    /// Frames of the viewer over one 200 × 100 picture, with `events` in
    /// the frame at each time; returns the notes.
    fn run(frames: &[(f64, Vec<egui::Event>)]) -> Vec<PictureNote> {
        let ctx = egui::Context::default();
        crate::apply_theme(&ctx);
        let texture = ctx.load_texture(
            "test.picture",
            egui::ColorImage::filled([200, 100], Color32::GRAY),
            egui::TextureOptions::LINEAR,
        );
        let shown = [Picture {
            label: "reference.png".to_owned(),
            image: Ok((texture, egui::vec2(200.0, 100.0))),
        }];
        let mut view = PictureView::default();
        let mut notes = Vec::new();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0));
        for (time, events) in frames {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                time: Some(*time),
                events: events.clone(),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                pictures(ui, &shown, &mut view, &mut notes);
            })
            .textures_delta
            .clear();
        }
        notes
    }

    fn press(at: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// R326: a click on the picture pins a numbered note on that spot, and
    /// a drag moves the picture without pinning anything.
    #[test]
    fn a_click_pins_a_note_and_a_drag_does_not() {
        let at = egui::pos2(500.0, 300.0);
        let notes = run(&[
            (0.0, vec![egui::Event::PointerMoved(at)]),
            (0.05, vec![press(at, true)]),
            (0.1, vec![press(at, false)]),
            (0.2, Vec::new()),
        ]);
        assert_eq!(notes.len(), 1, "the click pinned one note");
        assert_eq!(notes[0].picture, 0);
        assert!((0.0..=1.0).contains(&notes[0].x) && (0.0..=1.0).contains(&notes[0].y));

        let far = egui::pos2(700.0, 380.0);
        let dragged = run(&[
            (0.0, vec![egui::Event::PointerMoved(at)]),
            (0.05, vec![press(at, true)]),
            (0.1, vec![egui::Event::PointerMoved(far)]),
            (0.15, vec![press(far, false)]),
            (0.25, Vec::new()),
        ]);
        assert!(dragged.is_empty(), "a drag pins nothing");
    }
}

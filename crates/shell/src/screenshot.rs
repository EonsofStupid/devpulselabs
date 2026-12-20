//! The real-window screenshot harness, shared by the app's startup, the app
//! itself, and the coding AIs' approval card (`dpl-dev-fold`).

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// Where the requested screenshot lands. egui hands a screenshot to the
/// callback its request carried (0.38); the slot lives in the context's
/// memory, so the callers keep only a frame count.
type Slot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// Returns the screenshot verdict once captured, or on timeout.
pub fn frame(
    ctx: &egui::Context,
    path: Option<&Path>,
    frames: &mut u32,
    target: u32,
) -> Option<bool> {
    let path = path?;
    *frames = frames.saturating_add(1);
    let target = target.max(1);
    let slot_id = egui::Id::unique("dpl_shell::screenshot");
    if *frames == target {
        let slot = Slot::default();
        ctx.data_mut(|data| data.insert_temp(slot_id, Arc::clone(&slot)));
        ctx.request_screenshot(move |image| {
            *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
        });
    }
    let captured = ctx
        .data(|data| data.get_temp::<Slot>(slot_id))
        .and_then(|slot| slot.lock().unwrap_or_else(PoisonError::into_inner).take());
    if let Some(image) = captured {
        let [width, height] = image.resolution();
        let rgba: Vec<u8> = image
            .pixels()
            .iter()
            .flat_map(|pixel| pixel.to_array())
            .collect();
        return Some(
            match image::RgbaImage::from_raw(width as u32, height as u32, rgba)
                .map(|buffer| buffer.save(path))
            {
                Some(Ok(())) => {
                    eprintln!("screenshot written: {}", path.display());
                    true
                }
                other => {
                    eprintln!("screenshot FAILED: {other:?}");
                    false
                }
            },
        );
    }
    ctx.request_repaint();
    if *frames > target.saturating_add(300) {
        eprintln!("screenshot never arrived after 300 frames");
        return Some(false);
    }
    None
}

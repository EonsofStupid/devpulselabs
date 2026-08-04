//! The ColdLight generator — the palette ENGINE, ported faithfully.
//!
//! `tokens/hues.json` (anchor {hue, chroma} + named curves) and
//! `tokens/fluid.json` (min/max rem pairs) are the AUTHORED sources, vendored
//! verbatim from the prior repo. This build script is the Rust port of
//! `generate-scales.mjs` + `fluid-axis.mjs`: every hue resolves to a 13-step
//! OKLCH ladder via a LIGHTNESS curve × a CHROMA-multiplier curve (NOT a flat
//! constant-chroma ramp — the curves are the whole point), converted to sRGB
//! with gamut clamping by `palette`, and emitted as `Color32` constants.
//! Fluid tokens become methods on `Fluid` with precomputed XY-clamp slopes.
//!
//! Editing a token JSON and running `cargo build` IS the design build.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use palette::{Clamp, IntoColor, Oklch, Srgb};

const LADDER_STEPS: [u32; 13] = [
    25, 50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950, 975,
];
/// Never pure black from a curve — authored overrides opt out by existing.
const LIGHTNESS_FLOOR: f64 = 0.10;

/// Target lightness per step, per curve. Ported verbatim.
fn lightness(curve: &str) -> Option<[f64; 13]> {
    Some(match curve {
        "brand" | "perceptual" => [
            0.99, 0.98, 0.95, 0.90, 0.84, 0.79, 0.72, 0.62, 0.52, 0.42, 0.32, 0.22, 0.14,
        ],
        "neutral" => [
            0.99, 0.98, 0.94, 0.86, 0.72, 0.58, 0.44, 0.32, 0.24, 0.20, 0.16, 0.13, 0.11,
        ],
        "muted" => [
            0.97, 0.94, 0.88, 0.80, 0.72, 0.62, 0.52, 0.44, 0.36, 0.28, 0.22, 0.16, 0.12,
        ],
        "high-contrast" => [
            0.995, 0.99, 0.96, 0.90, 0.82, 0.72, 0.60, 0.48, 0.36, 0.26, 0.18, 0.14, 0.10,
        ],
        "low-key" => [
            0.85, 0.78, 0.70, 0.62, 0.54, 0.46, 0.38, 0.32, 0.26, 0.22, 0.18, 0.14, 0.11,
        ],
        "luminous" => [
            0.99, 0.97, 0.94, 0.90, 0.86, 0.82, 0.78, 0.72, 0.60, 0.46, 0.34, 0.24, 0.15,
        ],
        _ => return None,
    })
}

/// Chroma multiplier per step, per curve. Ported verbatim.
fn chroma_mult(curve: &str) -> Option<[f64; 13]> {
    Some(match curve {
        "linear-to-500" => [
            0.08, 0.15, 0.30, 0.55, 0.80, 0.95, 1.0, 1.0, 0.90, 0.75, 0.55, 0.35, 0.22,
        ],
        "flat" => [1.0; 13],
        "soft" => [
            0.25, 0.40, 0.55, 0.70, 0.85, 0.95, 1.0, 0.95, 0.85, 0.70, 0.55, 0.40, 0.28,
        ],
        "peak-at-400" => [
            0.12, 0.22, 0.40, 0.68, 0.90, 1.0, 0.95, 0.82, 0.68, 0.55, 0.42, 0.28, 0.18,
        ],
        "peak-at-600" => [
            0.08, 0.15, 0.28, 0.48, 0.68, 0.85, 0.95, 1.0, 0.98, 0.85, 0.65, 0.42, 0.26,
        ],
        "bloom" => [
            0.45, 0.60, 0.75, 0.88, 0.96, 1.0, 0.98, 0.88, 0.72, 0.55, 0.38, 0.24, 0.14,
        ],
        _ => return None,
    })
}

fn oklch_to_rgb8(l: f64, c: f64, h: f64) -> (u8, u8, u8) {
    let rgb: Srgb = Oklch::new(l as f32, c as f32, h as f32).into_color();
    // Gamut handling: clamp components — the same clipping culori's formatHex
    // applied in the JS pipeline ("hex is a convenience mirror; components are
    // truth" — and we, like the browser, must land in sRGB to paint).
    let rgb = rgb.clamp();
    let (r, g, b) = rgb.into_format::<u8>().into_components();
    (r, g, b)
}

fn ident(name: &str) -> String {
    name.replace('-', "_")
}

fn main() {
    println!("cargo:rerun-if-changed=tokens/hues.json");
    println!("cargo:rerun-if-changed=tokens/fluid.json");
    println!("cargo:rerun-if-changed=tokens/motion.json");
    println!("cargo:rerun-if-changed=tokens/moods.json");
    println!("cargo:rerun-if-changed=tokens/fonts.json");
    println!("cargo:rerun-if-changed=assets/fonts");
    println!("cargo:rerun-if-changed=tokens/presets.json");
    println!("cargo:rerun-if-changed=tokens/traits.json");
    println!("cargo:rerun-if-changed=tokens/icons.json");
    println!("cargo:rerun-if-changed=tokens/slots.json");
    println!("cargo:rerun-if-changed=assets/lucide");
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");

    generate_ramps(&out_dir);
    generate_fluid(&out_dir);
    generate_motion(&out_dir);
    generate_aurora(&out_dir);
    generate_moods(&out_dir);
    generate_fonts(&out_dir);
    generate_presets(&out_dir);
    generate_traits(&out_dir);
    generate_icons(&out_dir);
    generate_slots(&out_dir);
}

// ── slots — the 9th source: the semantic color slots ────────────────────

/// tokens/slots.json → `pub mod surface` + `pub mod ink`.
///
/// These are the most-painted colors in the app, and they used to be
/// hand-typed hex INSIDE `coldlight/src` — the generator's own output
/// bypassed by the generator's own crate. Now each slot is a `{hue, step}`
/// ref resolved through the SAME ladder as everything else, so there is
/// exactly one source of color truth and a slot is retunable by editing a
/// step. Unknown hue or off-ladder step FAILS THE BUILD, the manifest⇄truth
/// law fonts/presets/traits already carry.
///
/// Emitted as `const` because `generate_traits` puts `surface::WELL` and
/// friends inside a `static TRAITS` initializer.
fn generate_slots(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/slots.json").expect("read slots.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse slots.json");

    // The ladder, rebuilt from the same authored source generate_ramps reads,
    // so a slot resolves to the identical color the pool emits.
    let hues_doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string("tokens/hues.json").expect("read hues.json"))
            .expect("parse hues.json");
    let mut ladders: BTreeMap<String, [(u8, u8, u8); 13]> = BTreeMap::new();
    for group in hues_doc["groups"]
        .as_object()
        .expect("hues.json: groups")
        .values()
    {
        for hue in group["hues"].as_array().expect("group.hues") {
            let id = hue["id"].as_str().expect("hue.id").to_string();
            let anchor_h = hue["hue"].as_f64().unwrap_or(0.0);
            let anchor_c = hue["chroma"].as_f64().unwrap_or(0.0);
            let l_map = lightness(hue["curve"].as_str().unwrap_or("brand")).expect("curve");
            let c_map =
                chroma_mult(hue["chromaCurve"].as_str().unwrap_or("linear-to-500")).expect("curve");
            let overrides = hue.get("overrides").and_then(|o| o.as_object());
            let mut steps = [(0u8, 0u8, 0u8); 13];
            for (i, step) in LADDER_STEPS.iter().enumerate() {
                let ov = overrides.and_then(|o| o.get(&step.to_string()));
                let l = ov
                    .and_then(|o| o.get("l"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(l_map[i]);
                let c = ov
                    .and_then(|o| o.get("c"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or((anchor_c * c_map[i]).clamp(0.0, 1.0));
                let h = ov
                    .and_then(|o| o.get("h"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(anchor_h);
                steps[i] = oklch_to_rgb8(l, c, h);
            }
            ladders.insert(id, steps);
        }
    }

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/slots.json — DO NOT EDIT.\n\
         // Every value below is a {{hue, step}} ref resolved through the ladder;\n\
         // no color is authored here."
    )
    .unwrap();

    for (module, doc_line) in [
        (
            "surface",
            "The dark stack — the planes everything is framed against.",
        ),
        ("ink", "The text stack — what is READ, over the surfaces."),
    ] {
        let slots = doc[module]
            .as_array()
            .unwrap_or_else(|| panic!("slots.json: {module}[]"));
        assert!(!slots.is_empty(), "slots.json: {module} is empty");
        writeln!(
            code,
            "/// {doc_line}\npub mod {module} {{\n    use egui::Color32;"
        )
        .unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for slot in slots {
            let id = slot["id"].as_str().expect("slot.id");
            let hue = slot["hue"].as_str().expect("slot.hue");
            let step = slot["step"].as_u64().expect("slot.step") as u32;
            let blurb = slot["blurb"].as_str().expect("slot.blurb");
            assert!(
                seen.insert(id.to_string()),
                "slot {module}::{id}: duplicate id"
            );
            let ladder = ladders
                .get(hue)
                .unwrap_or_else(|| panic!("slot {module}::{id}: unknown hue {hue:?}"));
            let idx = LADDER_STEPS
                .iter()
                .position(|s| *s == step)
                .unwrap_or_else(|| {
                    panic!("slot {module}::{id}: step {step} is not in LADDER_STEPS")
                });
            let (r, g, b) = ladder[idx];
            writeln!(
                code,
                "    /// {blurb}\n    ///\n    /// `{hue}` step {step} → #{r:02x}{g:02x}{b:02x}.\n    \
                 pub const {id}: Color32 = Color32::from_rgb({r}, {g}, {b});"
            )
            .unwrap();
        }
        writeln!(code, "}}").unwrap();
    }

    std::fs::write(Path::new(out_dir).join("slots_gen.rs"), code).expect("write slots_gen.rs");
}

// ── icons — the 8th source: the vendored Lucide pool (ADR-015) ──────────

/// Flattening tolerance in the 24-unit viewBox: 0.02 units of error is
/// sub-pixel out past 500 px icon renders.
const ICON_TOLERANCE: f32 = 0.02;

/// tokens/icons.json → the ICONS registry. Geometry is tessellated HERE
/// (dpl-svg) so runtime never parses SVG; an entry whose SVG is missing
/// or sits outside the icon subset FAILS THE BUILD — the manifest⇄truth
/// law fonts use. Only registry-referenced icons enter the binary; the
/// vendored pool on disk is the authored source.
fn generate_icons(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/icons.json").expect("read icons.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse icons.json");
    let icons = doc["icons"].as_array().expect("icons.json: icons[]");
    assert!(!icons.is_empty(), "icons.json: empty");

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/icons.json + assets/lucide — DO NOT EDIT."
    )
    .unwrap();
    let mut match_arms = String::new();
    let mut seen = std::collections::BTreeSet::new();
    writeln!(code, "pub static ICONS: &[IconDef] = &[").unwrap();
    for (n, ic) in icons.iter().enumerate() {
        let id = ic["id"].as_str().expect("icon.id");
        let lucide = ic["lucide"].as_str().expect("icon.lucide");
        let label = ic["label"].as_str().expect("icon.label");
        let blurb = ic["blurb"].as_str().expect("icon.blurb");
        assert!(seen.insert(id.to_string()), "icon {id}: duplicate id");
        let path = format!("assets/lucide/icons/{lucide}.svg");
        let svg = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!("icon {id}: {path} is missing — the vendored pool is the source of truth")
        });
        let tess = dpl_svg::tessellate_icon(&svg, ICON_TOLERANCE)
            .unwrap_or_else(|e| panic!("icon {id} ({lucide}): {e}"));
        let (vx, vy, vw, vh) = tess.viewbox;
        let mut verts = String::new();
        for (x, y) in &tess.vertices {
            write!(verts, "({x}f32,{y}f32),").unwrap();
        }
        let mut idxs = String::new();
        for i in &tess.indices {
            write!(idxs, "{i},").unwrap();
        }
        writeln!(
            code,
            "    IconDef {{ id: {id:?}, label: {label:?}, lucide: {lucide:?}, blurb: {blurb:?}, \
             viewbox: ({vx}f32, {vy}f32, {vw}f32, {vh}f32), \
             vertices: &[{verts}], indices: &[{idxs}] }},"
        )
        .unwrap();
        writeln!(match_arms, "        {id:?} => Some(&ICONS[{n}]),").unwrap();
    }
    writeln!(code, "];").unwrap();
    writeln!(code, "pub const ICON_COUNT: usize = {};", icons.len()).unwrap();
    writeln!(
        code,
        "/// Every registry icon, by semantic id. Unknown → None, never a panic."
    )
    .unwrap();
    writeln!(
        code,
        "pub fn icon_def(id: &str) -> Option<&'static IconDef> {{\n    match id {{"
    )
    .unwrap();
    code.push_str(&match_arms);
    writeln!(code, "        _ => None,\n    }}\n}}").unwrap();

    std::fs::write(Path::new(out_dir).join("icons_gen.rs"), code).expect("write icons_gen.rs");
}

// ── fonts — the vendored pool (the 5th token source) ────────────────────

/// tokens/fonts.json → the FONTS registry. The manifest⇄disk contract is
/// enforced HERE: an entry whose TTF is missing fails the build, so a font
/// can never silently vanish from the runtime.
fn generate_fonts(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/fonts.json").expect("read fonts.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse fonts.json");
    let fonts = doc["fonts"].as_array().expect("fonts.json: fonts");
    assert!(!fonts.is_empty(), "fonts.json: empty pool");

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/fonts.json — DO NOT EDIT."
    )
    .unwrap();
    writeln!(code, "pub static FONTS: &[FontDef] = &[").unwrap();
    for f in fonts {
        let id = f["id"].as_str().expect("font.id");
        let label = f["label"].as_str().expect("font.label");
        let class = f["class"].as_str().expect("font.class");
        let file = f["file"].as_str().expect("font.file");
        let blurb = f["blurb"].as_str().expect("font.blurb");
        assert!(
            matches!(class, "display" | "retro" | "ui" | "mono"),
            "font {id}: unknown class {class:?}"
        );
        assert!(
            std::path::Path::new("assets/fonts").join(file).is_file(),
            "font {id}: assets/fonts/{file} is missing — vendor the TTF"
        );
        writeln!(
            code,
            "    FontDef {{ id: {id:?}, label: {label:?}, class: {class:?}, blurb: {blurb:?}, \
             bytes: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/assets/fonts/{file}\")) }},"
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    writeln!(code, "pub const FONT_COUNT: usize = {};", fonts.len()).unwrap();

    std::fs::write(Path::new(out_dir).join("fonts_gen.rs"), code).expect("write fonts_gen.rs");
}

// ── moods — the backdrop's authored multi-hue treatments ────────────────

/// tokens/moods.json → the mood registry. DATA only (hue ids + steps);
/// colors resolve through the generated pool at runtime, so the pool stays
/// the single source of color truth. The build FAILS on a mood with fewer
/// than 3 stops ("a mood is never one color") or an unknown ladder step.
fn generate_moods(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/moods.json").expect("read moods.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse moods.json");
    let moods = doc["moods"].as_array().expect("moods.json: moods[]");

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/moods.json — DO NOT EDIT."
    )
    .unwrap();
    writeln!(
        code,
        "/// An authored backdrop treatment: multi-hue gradient stops (resolved\n\
         /// through the pool), a legibility-scrim alpha, and an accent hue.\n\
         #[derive(Debug, Clone, Copy)]\npub struct Mood {{\n    pub name: &'static str,\n    \
         pub stops: &'static [(&'static str, u32)],\n    pub scrim: u8,\n    \
         pub accent: &'static str,\n}}"
    )
    .unwrap();

    let mut entries = String::new();
    for m in moods {
        let name = m["name"].as_str().expect("mood.name");
        let stops = m["stops"].as_array().expect("mood.stops");
        assert!(
            stops.len() >= 3,
            "mood \"{name}\": a mood is never one color — needs ≥3 stops"
        );
        let mut stop_code = String::new();
        for s in stops {
            let pair = s.as_array().expect("stop [hue, step]");
            let hue = pair[0].as_str().expect("stop hue id");
            let step = pair[1].as_u64().expect("stop step") as u32;
            assert!(
                LADDER_STEPS.contains(&step),
                "mood \"{name}\": step {step} is not in LADDER_STEPS"
            );
            write!(stop_code, "({hue:?}, {step}), ").unwrap();
        }
        let scrim = m["scrim"].as_u64().expect("mood.scrim") as u8;
        let accent = m["accent"].as_str().expect("mood.accent");
        writeln!(
            entries,
            "    Mood {{ name: {name:?}, stops: &[{stop_code}], scrim: {scrim}, accent: {accent:?} }},"
        )
        .unwrap();
    }
    writeln!(code, "pub static MOODS: [Mood; {}] = [", moods.len()).unwrap();
    code.push_str(&entries);
    writeln!(code, "];").unwrap();
    writeln!(code, "pub const MOOD_COUNT: usize = {};", moods.len()).unwrap();

    std::fs::write(Path::new(out_dir).join("moods_gen.rs"), code).expect("write moods_gen.rs");
}

// ── the aurora backdrop gradient ────────────────────────────────────────

/// The old mainpage base layer, ported verbatim: `--gradient-teal-aurora`,
/// a 135° linear gradient interpolated IN OKLCH (interpolating the same
/// stops in sRGB looks duller — the color space is part of the design).
/// Stops from the old generated theme.css: teal-900/500/300/100.
const AURORA_STOPS: [(f64, f64, f64, f64); 4] = [
    (0.00, 0.32, 0.0798, 190.0),
    (0.25, 0.72, 0.1450, 190.0),
    (0.55, 0.84, 0.1160, 190.0),
    (1.00, 0.95, 0.0435, 190.0),
];
/// The old `--color-surface` under the scrim: oklch(0.12 0.01 220).
const SCRIM_LCH: (f64, f64, f64) = (0.12, 0.01, 220.0);
const AURORA_SAMPLES: usize = 33;

fn generate_aurora(out_dir: &str) {
    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs (aurora stops + scrim base) — DO NOT EDIT."
    )
    .unwrap();
    write!(
        code,
        "pub static AURORA: [egui::Color32; {AURORA_SAMPLES}] = ["
    )
    .unwrap();
    for i in 0..AURORA_SAMPLES {
        let t = i as f64 / (AURORA_SAMPLES - 1) as f64;
        // Piecewise-linear between the authored stops, in oklch.
        let (mut l, mut c, mut h) = {
            let last = AURORA_STOPS[AURORA_STOPS.len() - 1];
            (last.1, last.2, last.3)
        };
        for w in AURORA_STOPS.windows(2) {
            let (t0, l0, c0, h0) = w[0];
            let (t1, l1, c1, h1) = w[1];
            if t <= t1 {
                let f = if t1 > t0 {
                    ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                l = l0 + (l1 - l0) * f;
                c = c0 + (c1 - c0) * f;
                h = h0 + (h1 - h0) * f;
                break;
            }
        }
        let (r, g, b) = oklch_to_rgb8(l, c, h);
        write!(code, "egui::Color32::from_rgb({r},{g},{b}),").unwrap();
    }
    writeln!(code, "];").unwrap();
    let (r, g, b) = oklch_to_rgb8(SCRIM_LCH.0, SCRIM_LCH.1, SCRIM_LCH.2);
    writeln!(code, "/// The surface color the old scrim was built from.").unwrap();
    writeln!(code, "pub const SCRIM_RGB: (u8, u8, u8) = ({r}, {g}, {b});").unwrap();
    std::fs::write(Path::new(out_dir).join("aurora_gen.rs"), code).expect("write aurora_gen.rs");
}

// ── motion ──────────────────────────────────────────────────────────────

/// tokens/motion.json → named `Effect` consts + the effect registry. The
/// eval math (bezier, stagger, loop) lives in src; only DATA is generated.
fn generate_motion(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/motion.json").expect("read motion.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse motion.json");
    let eases = doc["eases"].as_object().expect("motion.json: eases");
    let effects = doc["effects"].as_object().expect("motion.json: effects");
    let durations = doc["durations"]
        .as_object()
        .expect("motion.json: durations");

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/motion.json — DO NOT EDIT."
    )
    .unwrap();
    for (name, d) in durations {
        writeln!(
            code,
            "pub const DUR_{}: f32 = {}f32;",
            ident(name).to_uppercase(),
            d.as_f64().expect("duration")
        )
        .unwrap();
    }

    let ease_of = |name: &str| -> String {
        let p = eases
            .get(name)
            .and_then(|e| e.as_array())
            .unwrap_or_else(|| panic!("effect references unknown ease \"{name}\""));
        let v: Vec<f64> = p.iter().map(|x| x.as_f64().expect("ease point")).collect();
        format!("Ease({}f32, {}f32, {}f32, {}f32)", v[0], v[1], v[2], v[3])
    };
    for name in eases.keys() {
        writeln!(
            code,
            "pub const EASE_{}: Ease = {};",
            ident(name).to_uppercase(),
            ease_of(name)
        )
        .unwrap();
    }

    let mut match_arms = String::new();
    for (name, fx) in effects {
        let dur = fx["dur"].as_f64().expect("effect.dur");
        let delay = fx.get("delay").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let stagger = fx.get("stagger").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let looped = fx.get("loop").and_then(|v| v.as_bool()).unwrap_or(false);
        let ease = ease_of(fx["ease"].as_str().expect("effect.ease"));
        let konst = ident(name).to_uppercase();
        writeln!(
            code,
            "pub const {konst}: Effect = Effect {{ dur: {dur}f32, delay: {delay}f32, \
             stagger: {stagger}f32, ease: {ease}, looped: {looped} }};"
        )
        .unwrap();
        writeln!(match_arms, "        {name:?} => Some(&{konst}),").unwrap();
    }
    writeln!(code, "pub const EFFECT_COUNT: usize = {};", effects.len()).unwrap();
    writeln!(
        code,
        "/// Every named effect. Unknown → None, never a panic."
    )
    .unwrap();
    writeln!(
        code,
        "pub fn effect(name: &str) -> Option<&'static Effect> {{\n    match name {{"
    )
    .unwrap();
    code.push_str(&match_arms);
    writeln!(code, "        _ => None,\n    }}\n}}").unwrap();

    std::fs::write(Path::new(out_dir).join("motion_gen.rs"), code).expect("write motion_gen.rs");
}

// ── color ladders ───────────────────────────────────────────────────────

fn generate_ramps(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/hues.json").expect("read hues.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse hues.json");
    let groups = doc["groups"].as_object().expect("hues.json: groups");

    let mut code = String::new();
    let mut group_lists: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut match_arms = String::new();
    let mut total = 0usize;

    writeln!(
        code,
        "// GENERATED by build.rs from tokens/hues.json — DO NOT EDIT."
    )
    .unwrap();
    writeln!(
        code,
        "pub const LADDER_STEPS: [u32; 13] = {LADDER_STEPS:?};"
    )
    .unwrap();
    writeln!(
        code,
        "#[derive(Debug, Clone, Copy)]\npub struct Ramp {{ pub steps: [egui::Color32; 13] }}"
    )
    .unwrap();

    for (group_name, group) in groups {
        let hues = group["hues"].as_array().expect("group.hues");
        for hue in hues {
            let id = hue["id"].as_str().expect("hue.id").to_string();
            let anchor_h = hue["hue"].as_f64().unwrap_or(0.0);
            let anchor_c = hue["chroma"].as_f64().unwrap_or(0.0);
            let curve = hue["curve"].as_str().unwrap_or("brand");
            let chroma_curve = hue["chromaCurve"].as_str().unwrap_or("linear-to-500");
            let l_map = lightness(curve)
                .unwrap_or_else(|| panic!("hue \"{id}\": unknown curve \"{curve}\""));
            let c_map = chroma_mult(chroma_curve)
                .unwrap_or_else(|| panic!("hue \"{id}\": unknown chromaCurve \"{chroma_curve}\""));
            let overrides = hue.get("overrides").and_then(|o| o.as_object());

            let mut steps_code = String::new();
            for (i, step) in LADDER_STEPS.iter().enumerate() {
                let ov = overrides.and_then(|o| o.get(&step.to_string()));
                let l = ov
                    .and_then(|o| o.get("l"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(l_map[i]);
                let c = ov
                    .and_then(|o| o.get("c"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or((anchor_c * c_map[i]).clamp(0.0, 1.0));
                let h = ov
                    .and_then(|o| o.get("h"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(anchor_h);
                // The never-pure-black floor — curves may not go below it;
                // an authored override opts out by existing.
                if l < LIGHTNESS_FLOOR && ov.is_none() {
                    panic!(
                        "hue \"{id}\" step {step}: L={l:.3} < {LIGHTNESS_FLOOR} — never pure black. \
                         Raise the curve or author an override."
                    );
                }
                let (r, g, b) = oklch_to_rgb8(l, c, h);
                write!(steps_code, "egui::Color32::from_rgb({r},{g},{b}),").unwrap();
            }

            let konst = format!("R_{}", ident(&id).to_uppercase());
            writeln!(
                code,
                "pub static {konst}: Ramp = Ramp {{ steps: [{steps_code}] }};"
            )
            .unwrap();
            writeln!(match_arms, "        {:?} => Some(&{konst}),", id).unwrap();
            group_lists.entry(group_name.clone()).or_default().push(id);
            total += 1;
        }
    }

    writeln!(
        code,
        "/// Every hue in the pool, by id. Unknown → None, never a panic."
    )
    .unwrap();
    writeln!(
        code,
        "pub fn ramp(id: &str) -> Option<&'static Ramp> {{\n    match id {{"
    )
    .unwrap();
    code.push_str(&match_arms);
    writeln!(code, "        _ => None,\n    }}\n}}").unwrap();

    writeln!(code, "pub const HUE_COUNT: usize = {total};").unwrap();
    writeln!(
        code,
        "/// (group, hue ids) — registry order, for the gallery gate."
    )
    .unwrap();
    writeln!(
        code,
        "pub static HUE_GROUPS: [(&str, &[&str]); {}] = [",
        group_lists.len()
    )
    .unwrap();
    for (g, ids) in &group_lists {
        let list = ids
            .iter()
            .map(|i| format!("{i:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(code, "    ({g:?}, &[{list}]),").unwrap();
    }
    writeln!(code, "];").unwrap();

    std::fs::write(Path::new(out_dir).join("ramps_gen.rs"), code).expect("write ramps_gen.rs");
}

// ── fluid clamps ────────────────────────────────────────────────────────

/// The XY windows — ported verbatim from fluid-axis.mjs.
const FLUID_X: (f64, f64) = (24.0, 120.0); // rem
const FLUID_Y: (f64, f64) = (40.0, 100.0); // rem
const XY_Y_SHARE: f64 = 0.5;

fn generate_fluid(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/fluid.json").expect("read fluid.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse fluid.json");
    let groups = doc["groups"].as_object().expect("fluid.json: groups");

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/fluid.json — DO NOT EDIT."
    )
    .unwrap();
    writeln!(code, "impl Fluid {{").unwrap();

    let mut names: Vec<String> = Vec::new();
    for group in groups.values() {
        for t in group["tokens"].as_array().expect("group.tokens") {
            let name = t["name"].as_str().expect("token.name");
            let min = t["min"].as_f64().expect("token.min");
            let max = t["max"].as_f64().expect("token.max");
            // fluidRange, axis "xy": half the travel rides width, half height.
            let travel = max - min;
            let slope = (travel * (1.0 - XY_Y_SHARE)) / (FLUID_X.1 - FLUID_X.0);
            let slope_y = (travel * XY_Y_SHARE) / (FLUID_Y.1 - FLUID_Y.0);
            let intercept = min - slope * FLUID_X.0 - slope_y * FLUID_Y.0;
            // Emit shortest-round-trip f32 literals — raw f64 digits trip
            // the gate (clippy::excessive_precision) for zero gain at f32.
            let f = |v: f64| format!("{}", v as f32);
            writeln!(
                code,
                "    /// `{name}`: clamp({min}rem … {max}rem), XY-interpolated.\n    \
                 pub fn {}(&self) -> f32 {{ self.eval({}f32, {}f32, {}f32, {}f32, {}f32) }}",
                ident(name),
                f(min),
                f(max),
                f(slope),
                f(slope_y),
                f(intercept)
            )
            .unwrap();
            names.push(name.to_string());
        }
    }
    writeln!(code, "}}").unwrap();
    writeln!(
        code,
        "pub const FLUID_TOKEN_COUNT: usize = {};",
        names.len()
    )
    .unwrap();
    // The names, enumerable — dpl-doc validates size refs against this.
    writeln!(
        code,
        "pub static FLUID_TOKEN_NAMES: &[&str] = &[{}];",
        names
            .iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();

    std::fs::write(Path::new(out_dir).join("fluid_gen.rs"), code).expect("write fluid_gen.rs");
}

// ── presets — the 6th source: named bundles of refs ─────────────────────

/// tokens/presets.json → LOOK_PRESETS / MOTION_PRESETS. A preset is DATA
/// over the other registries; every ref is cross-checked HERE against the
/// authored sources, so an unknown font/mood/effect/ambience fails the
/// build — the same manifest⇄truth law fonts use.
fn generate_presets(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/presets.json").expect("read presets.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse presets.json");

    let fonts_doc: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("tokens/fonts.json").expect("read fonts.json"),
    )
    .expect("parse fonts.json");
    let font_ids: Vec<String> = fonts_doc["fonts"]
        .as_array()
        .expect("fonts.json: fonts")
        .iter()
        .map(|f| f["id"].as_str().expect("font.id").to_string())
        .collect();

    let moods_doc: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("tokens/moods.json").expect("read moods.json"),
    )
    .expect("parse moods.json");
    let mood_names: Vec<String> = moods_doc["moods"]
        .as_array()
        .expect("moods.json: moods[]")
        .iter()
        .map(|m| m["name"].as_str().expect("mood.name").to_string())
        .collect();

    let motion_doc: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string("tokens/motion.json").expect("read motion.json"),
    )
    .expect("parse motion.json");
    let effect_ids: Vec<String> = motion_doc["effects"]
        .as_object()
        .expect("motion.json: effects")
        .keys()
        .cloned()
        .collect();
    const AMBIENCES: [&str; 3] = ["pulse", "drift", "rings"];

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/presets.json — DO NOT EDIT."
    )
    .unwrap();

    let looks = doc["look"].as_array().expect("presets.json: look[]");
    writeln!(code, "pub static LOOK_PRESETS: &[LookPreset] = &[").unwrap();
    for p in looks {
        let id = p["id"].as_str().expect("look.id");
        let label = p["label"].as_str().expect("look.label");
        let blurb = p["blurb"].as_str().expect("look.blurb");
        let font = p["font"].as_str().expect("look.font");
        let moods = p["moods"].as_array().expect("look.moods");
        assert_eq!(moods.len(), 2, "look {id}: exactly 2 moods");
        let (a, b) = (
            moods[0].as_str().expect("mood ref"),
            moods[1].as_str().expect("mood ref"),
        );
        let motion = p["motion"].as_str().expect("look.motion");
        let ambience = p["ambience"].as_str();
        assert!(
            font_ids.iter().any(|f| f == font),
            "look {id}: unknown font {font:?}"
        );
        for m in [a, b] {
            assert!(
                mood_names.iter().any(|n| n == m),
                "look {id}: unknown mood {m:?}"
            );
        }
        assert!(
            effect_ids.iter().any(|e| e == motion),
            "look {id}: unknown motion {motion:?}"
        );
        if let Some(amb) = ambience {
            assert!(
                AMBIENCES.contains(&amb),
                "look {id}: unknown ambience {amb:?}"
            );
        }
        let amb_code = match ambience {
            Some(amb) => format!("Some({amb:?})"),
            None => "None".to_string(),
        };
        writeln!(
            code,
            "    LookPreset {{ id: {id:?}, label: {label:?}, blurb: {blurb:?}, font: {font:?}, \
             moods: ({a:?}, {b:?}), motion: {motion:?}, ambience: {amb_code} }},"
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    writeln!(
        code,
        "pub const LOOK_PRESET_COUNT: usize = {};",
        looks.len()
    )
    .unwrap();

    let motions = doc["motion"].as_array().expect("presets.json: motion[]");
    writeln!(code, "pub static MOTION_PRESETS: &[MotionPreset] = &[").unwrap();
    for p in motions {
        let id = p["id"].as_str().expect("motion.id");
        let label = p["label"].as_str().expect("motion.label");
        let blurb = p["blurb"].as_str().expect("motion.blurb");
        let enter = p["enter"].as_str().expect("motion.enter");
        assert!(
            effect_ids.iter().any(|e| e == enter),
            "motion preset {id}: unknown effect {enter:?}"
        );
        writeln!(
            code,
            "    MotionPreset {{ id: {id:?}, label: {label:?}, blurb: {blurb:?}, enter: {enter:?} }},"
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    writeln!(
        code,
        "pub const MOTION_PRESET_COUNT: usize = {};",
        motions.len()
    )
    .unwrap();

    std::fs::write(Path::new(out_dir).join("presets_gen.rs"), code).expect("write presets_gen.rs");
}

// ── traits — the stackable partial looks (docs/design/doctrine.md) ───────

/// tokens/traits.json → the TRAITS registry. A trait is DATA: per-axis
/// specs whose color refs are LADDER-RELATIVE ({tone:STEP}) or fixed pool
/// refs ({hue:ID,step:STEP}) or slots — resolved against a runtime Tone by
/// the compositor in src. Hue/step refs are cross-validated HERE against the
/// generated pool + LADDER_STEPS (unknown → build fails), the same
/// manifest⇄truth law fonts/presets use. NOTE: `anim` refs are carried
/// verbatim (deferred vocabulary) and not yet cross-checked against motion.
fn generate_traits(out_dir: &str) {
    let raw = std::fs::read_to_string("tokens/traits.json").expect("read traits.json");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse traits.json");
    let traits = doc["traits"].as_array().expect("traits.json: traits[]");
    assert!(!traits.is_empty(), "traits.json: empty");

    // Valid hue ids — collected from the same source generate_ramps reads.
    let hues_doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string("tokens/hues.json").expect("read hues.json"))
            .expect("parse hues.json");
    let mut hue_ids: Vec<String> = Vec::new();
    for group in hues_doc["groups"]
        .as_object()
        .expect("hues.json: groups")
        .values()
    {
        for hue in group["hues"].as_array().expect("group.hues") {
            hue_ids.push(hue["id"].as_str().expect("hue.id").to_string());
        }
    }

    const SURF_SLOTS: [&str; 6] = ["WELL", "BASE", "RAISED", "OVERLAY", "HAIRLINE", "CUT"];
    const INK_SLOTS: [&str; 5] = ["STRONG", "BASE", "MUTED", "SUBTLE", "ANNOTATE"];

    // A color ref JSON → a `ColorRef` Rust expression. Validates every ref.
    let color_ref = |v: &serde_json::Value, ctx: &str| -> String {
        let alpha = v.get("alpha").and_then(|a| a.as_u64()).unwrap_or(255);
        assert!(alpha <= 255, "{ctx}: alpha {alpha} > 255");
        let base = if let Some(step) = v.get("tone").and_then(|s| s.as_u64()) {
            assert!(
                LADDER_STEPS.contains(&(step as u32)),
                "{ctx}: tone step {step} not in LADDER_STEPS"
            );
            format!("ColorBase::ToneStep({step})")
        } else if let Some(hue) = v.get("hue").and_then(|h| h.as_str()) {
            let step = v
                .get("step")
                .and_then(|s| s.as_u64())
                .unwrap_or_else(|| panic!("{ctx}: hue ref needs a step"));
            assert!(
                hue_ids.iter().any(|h| h == hue),
                "{ctx}: unknown hue {hue:?}"
            );
            assert!(
                LADDER_STEPS.contains(&(step as u32)),
                "{ctx}: hue step {step} not in LADDER_STEPS"
            );
            format!("ColorBase::Hue({hue:?}, {step})")
        } else if let Some(slot) = v.get("surface").and_then(|s| s.as_str()) {
            assert!(
                SURF_SLOTS.contains(&slot),
                "{ctx}: unknown surface slot {slot:?}"
            );
            format!("ColorBase::Fixed(surface::{slot})")
        } else if let Some(slot) = v.get("ink").and_then(|s| s.as_str()) {
            assert!(
                INK_SLOTS.contains(&slot),
                "{ctx}: unknown ink slot {slot:?}"
            );
            format!("ColorBase::Fixed(ink::{slot})")
        } else if v.get("black").and_then(|b| b.as_bool()).unwrap_or(false) {
            "ColorBase::Fixed(egui::Color32::BLACK)".to_string()
        } else {
            panic!("{ctx}: color ref names no base ({v})");
        };
        format!("ColorRef {{ base: {base}, alpha: {alpha} }}")
    };

    let f32_lit = |v: f64| format!("{}f32", v as f32);

    // An axes JSON object → an `Axes { .. }` Rust expression (every field Option).
    let axes = |o: &serde_json::Value, ctx: &str| -> String {
        let opt_color = |key: &str| match o.get(key) {
            Some(v) => format!("Some({})", color_ref(v, &format!("{ctx}.{key}"))),
            None => "None".to_string(),
        };
        let edge = match o.get("edge") {
            Some(e) => format!(
                "Some(EdgeSpec {{ width: {}, color: {} }})",
                f32_lit(e["width"].as_f64().expect("edge.width")),
                color_ref(&e["color"], &format!("{ctx}.edge"))
            ),
            None => "None".to_string(),
        };
        let radius = match o.get("radius").and_then(|r| r.as_u64()) {
            Some(r) => format!("Some({r})"),
            None => "None".to_string(),
        };
        let font = match o.get("font").and_then(|f| f.as_str()) {
            Some(f) => format!("Some({f:?})"),
            None => "None".to_string(),
        };
        let shadows = match o.get("shadows").and_then(|s| s.as_array()) {
            Some(arr) => {
                let items: Vec<String> = arr
                    .iter()
                    .map(|s| {
                        let off = s["offset"].as_array().expect("shadow.offset");
                        format!(
                            "ShadowSpec {{ offset: [{}, {}], blur: {}, spread: {}, color: {} }}",
                            off[0].as_i64().expect("offset.0"),
                            off[1].as_i64().expect("offset.1"),
                            s["blur"].as_u64().expect("shadow.blur"),
                            s["spread"].as_u64().expect("shadow.spread"),
                            color_ref(&s["color"], &format!("{ctx}.shadow"))
                        )
                    })
                    .collect();
                format!("Some(&[{}])", items.join(", "))
            }
            None => "None".to_string(),
        };
        let back_glow = match o.get("back_glow").and_then(|s| s.as_array()) {
            Some(arr) => {
                let items: Vec<String> = arr
                    .iter()
                    .map(|g| {
                        format!(
                            "GlowSpec {{ color: {}, spread: {} }}",
                            color_ref(&g["color"], &format!("{ctx}.back_glow")),
                            f32_lit(g["spread"].as_f64().expect("glow.spread"))
                        )
                    })
                    .collect();
                format!("Some(&[{}])", items.join(", "))
            }
            None => "None".to_string(),
        };
        let tints = match o.get("tints").and_then(|s| s.as_array()) {
            Some(arr) => {
                let items: Vec<String> = arr
                    .iter()
                    .map(|t| {
                        format!(
                            "TintSpec {{ color: {}, dir: {} }}",
                            color_ref(&t["color"], &format!("{ctx}.tint")),
                            f32_lit(t["dir"].as_f64().expect("tint.dir"))
                        )
                    })
                    .collect();
                format!("Some(&[{}])", items.join(", "))
            }
            None => "None".to_string(),
        };
        let anim = match o.get("anim").and_then(|s| s.as_array()) {
            Some(arr) => {
                let items: Vec<String> = arr
                    .iter()
                    .map(|a| format!("{:?}", a.as_str().expect("anim id")))
                    .collect();
                format!("Some(&[{}])", items.join(", "))
            }
            None => "None".to_string(),
        };
        format!(
            "Axes {{ fill: {}, edge: {edge}, radius: {radius}, ink: {}, font: {font}, \
             shadows: {shadows}, back_glow: {back_glow}, tints: {tints}, anim: {anim} }}",
            opt_color("fill"),
            opt_color("ink")
        )
    };

    let mut code = String::new();
    writeln!(
        code,
        "// GENERATED by build.rs from tokens/traits.json — DO NOT EDIT."
    )
    .unwrap();
    writeln!(code, "pub static TRAITS: &[TraitDef] = &[").unwrap();
    for t in traits {
        let id = t["id"].as_str().expect("trait.id");
        let role = t["role"].as_str().expect("trait.role");
        assert!(
            matches!(role, "base" | "stack"),
            "trait {id}: role must be base|stack, got {role:?}"
        );
        let label = t["label"].as_str().expect("trait.label");
        let blurb = t["blurb"].as_str().expect("trait.blurb");
        let base = axes(t, &format!("trait[{id}]"));
        let hover = match t.get("hover") {
            Some(h) => format!("Some({})", axes(h, &format!("trait[{id}].hover"))),
            None => "None".to_string(),
        };
        let active = match t.get("active") {
            Some(a) => format!("Some({})", axes(a, &format!("trait[{id}].active"))),
            None => "None".to_string(),
        };
        writeln!(
            code,
            "    TraitDef {{ id: {id:?}, role: {role:?}, label: {label:?}, blurb: {blurb:?}, \
             base: {base}, hover: {hover}, active: {active} }},"
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    writeln!(code, "pub const TRAIT_COUNT: usize = {};", traits.len()).unwrap();

    std::fs::write(Path::new(out_dir).join("traits_gen.rs"), code).expect("write traits_gen.rs");
}

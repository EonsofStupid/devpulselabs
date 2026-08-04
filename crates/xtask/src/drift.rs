//! The DRIFT RATCHET — the gate's memory.
//!
//! ColdLight can generate a whole visual language, and for most of this
//! repo's life nothing ever *required* a surface to go through it. The
//! result was invisible: painters named stock egui families and improvised
//! colors beside a working compositor, and every pass reported green.
//!
//! This phase makes that number visible and monotonic. It counts named
//! defect classes per crate, compares them to a committed baseline, and
//! FAILS THE GATE on any increase. Existing violations are grandfathered —
//! this is a ratchet, not a cliff — but a new one cannot land, and the
//! baseline can only be blessed downward without an explicit override.
//!
//! The honesty rules matter more than the counting:
//! - `crates/coldlight` is exempt: it is the IMPLEMENTATION of every one of
//!   these primitives, not a consumer of them.
//! - Comment lines never count, so doc examples are not drift.
//! - Test modules never count: a `Color32::from_rgb` in an assertion is a
//!   fixture, not a painted surface.
//! - `ui.label(` is deliberately NOT a class. Text is text. Counting it
//!   would inflate the number by ~400 and make the ratchet a liar.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const BASELINE: &str = "docs/design/drift-baseline.tsv";

/// One named way a surface can bypass the design system.
struct Class {
    id: &'static str,
    /// Needles that each count as one violation where they appear.
    needles: &'static [&'static str],
    why: &'static str,
}

const CLASSES: &[Class] = &[
    Class {
        id: "family-bypass",
        needles: &[
            "FontId::proportional(",
            "FontId::monospace(",
            "FontFamily::Proportional",
            "FontFamily::Monospace",
        ],
        why: "names a stock egui family; use cl::type_id / cl::styled_type_id so the trait font axis can reach it",
    },
    Class {
        id: "raw-color",
        needles: &[
            "Color32::from_rgb(",
            "Color32::from_rgba_unmultiplied(",
            "Color32::from_rgba_premultiplied(",
        ],
        why: "improvised color; resolve through ramp()/Tone/ink/surface instead",
    },
    Class {
        id: "stock-control",
        needles: &["ui.button(", "selectable_label("],
        why: "interactive control outside the trait system; compose() it",
    },
    Class {
        id: "legacy-frame",
        needles: &["scatter_frame(", "card_frame("],
        why: "pre-trait bespoke frame helper; migrate into the trait system",
    },
];

/// Crates that IMPLEMENT or DESCRIBE these primitives rather than consume
/// them. `coldlight` is the implementation; `xtask` is this census itself,
/// whose needle literals would otherwise count as drift (it caught itself
/// on the first run) and which the structure audit already proves egui-free.
const EXEMPT: &[&str] = &["coldlight", "xtask"];

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut n = 0;
    let mut rest = haystack;
    while let Some(i) = rest.find(needle) {
        n += 1;
        rest = &rest[i + needle.len()..];
    }
    n
}

/// The crate key for a source path: the directory under `crates/` up to
/// `/src/`, so `crates/hubs/workbench/src/x.rs` → `hubs/workbench`.
fn crate_key(path: &Path) -> Option<String> {
    let s = path.to_string_lossy().replace('\\', "/");
    let after = s.strip_prefix("crates/")?;
    let idx = after.find("/src/")?;
    Some(after[..idx].to_string())
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "target" || name == ".git" {
                continue;
            }
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Census one file. Returns per-class counts.
///
/// Everything from the first `#[cfg(test)]` / `mod tests` line onward is
/// ignored: test fixtures are not painted surfaces.
fn census_file(text: &str) -> BTreeMap<&'static str, usize> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[cfg(test)]") || trimmed.starts_with("mod tests") {
            break;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        for class in CLASSES {
            let n: usize = class
                .needles
                .iter()
                .map(|needle| count_occurrences(line, needle))
                .sum();
            if n > 0 {
                *counts.entry(class.id).or_default() += n;
            }
        }
    }
    counts
}

/// (crate, class) -> count, for every non-exempt crate.
fn census() -> BTreeMap<(String, &'static str), usize> {
    let mut files = Vec::new();
    rust_sources(Path::new("crates"), &mut files);
    let mut totals: BTreeMap<(String, &'static str), usize> = BTreeMap::new();
    for file in files {
        let Some(key) = crate_key(&file) else {
            continue;
        };
        if EXEMPT.iter().any(|e| key == *e) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for (class, n) in census_file(&text) {
            *totals.entry((key.clone(), class)).or_default() += n;
        }
    }
    totals
}

fn read_baseline() -> Result<BTreeMap<(String, &'static str), usize>, String> {
    let path = Path::new(BASELINE);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let text =
        fs::read_to_string(path).map_err(|e| format!("drift: cannot read {BASELINE}: {e}"))?;
    let mut map = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let (Some(krate), Some(class), Some(count)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(format!("drift: {BASELINE}:{} is malformed", n + 1));
        };
        let class = CLASSES
            .iter()
            .find(|c| c.id == class)
            .ok_or_else(|| format!("drift: {BASELINE}:{} unknown class {class:?}", n + 1))?;
        let count: usize = count
            .trim()
            .parse()
            .map_err(|_| format!("drift: {BASELINE}:{} bad count {count:?}", n + 1))?;
        map.insert((krate.to_string(), class.id), count);
    }
    Ok(map)
}

fn write_baseline(totals: &BTreeMap<(String, &'static str), usize>) -> Result<(), String> {
    let mut out = String::from(
        "# GENERATED by `cargo xtask drift --bless` — the drift ratchet baseline.\n\
         # crate\\tclass\\tcount. Counts may only go DOWN; raising one needs\n\
         # `--bless --allow-raise` and an explanation in the PR.\n",
    );
    for ((krate, class), n) in totals {
        out.push_str(&format!("{krate}\t{class}\t{n}\n"));
    }
    fs::create_dir_all(Path::new(BASELINE).parent().unwrap_or(Path::new(".")))
        .map_err(|e| format!("drift: cannot create baseline dir: {e}"))?;
    fs::write(BASELINE, out).map_err(|e| format!("drift: cannot write {BASELINE}: {e}"))
}

pub fn drift(args: &[String]) -> Result<(), String> {
    println!("── drift ratchet ─────────────────────────────");
    let bless = args.iter().any(|a| a == "--bless");
    let allow_raise = args.iter().any(|a| a == "--allow-raise");

    let totals = census();
    let baseline = read_baseline()?;

    let mut keys: Vec<_> = totals.keys().chain(baseline.keys()).cloned().collect();
    keys.sort();
    keys.dedup();

    let mut raised: Vec<String> = Vec::new();
    let mut lowered: Vec<String> = Vec::new();
    let (mut now_total, mut was_total) = (0usize, 0usize);

    for key in &keys {
        let now = totals.get(key).copied().unwrap_or(0);
        let was = baseline.get(key).copied().unwrap_or(0);
        now_total += now;
        was_total += was;
        let (krate, class) = key;
        if now > was {
            raised.push(format!("  RAISED  {krate:<20} {class:<15} {was} → {now}"));
        } else if now < was {
            lowered.push(format!("  fixed   {krate:<20} {class:<15} {was} → {now}"));
        }
    }

    for line in &lowered {
        println!("{line}");
    }
    for line in &raised {
        println!("{line}");
    }
    println!("  ── total drift: {was_total} → {now_total}");

    if bless {
        if !raised.is_empty() && !allow_raise {
            return Err(format!(
                "drift: --bless refuses to RAISE {} count(s). The ratchet only turns one way.\n\
                 Fix them, or pass --bless --allow-raise and say why in the PR.",
                raised.len()
            ));
        }
        write_baseline(&totals)?;
        println!("  baseline blessed → {BASELINE}");
        return Ok(());
    }

    if !raised.is_empty() {
        let mut msg = format!(
            "drift: {} class(es) went UP — new work bypassed the design system:\n",
            raised.len()
        );
        for line in &raised {
            msg.push_str(line);
            msg.push('\n');
        }
        msg.push_str("\nWhat each class means:\n");
        for class in CLASSES {
            if raised.iter().any(|r| r.contains(class.id)) {
                msg.push_str(&format!("  {:<15} {}\n", class.id, class.why));
            }
        }
        msg.push_str(
            "\nFix the new sites, or `cargo xtask drift --bless --allow-raise` with a reason.",
        );
        return Err(msg);
    }

    println!("  ok — nothing new bypassed ColdLight");
    Ok(())
}

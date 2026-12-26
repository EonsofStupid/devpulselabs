//! The coding AIs' approval card (plan `ai-folder` §4.5): one window where
//! the operator answers a coding AI, a question to fold or a permission to
//! allow. Developer-only (architecture.md §1, devtools): it depends on
//! product crates, never the reverse, and is never in the release build.
//!
//! - `dpl-dev-fold mcp [--host claude|cursor] [--root <checkout>]` serves
//!   `fold_ask` and `fold_final` over stdio.
//! - `dpl-dev-fold card <round.json> [--window <w>x<h>] [--screenshot <png>
//!   [--shot-frame <n>]]` opens one round's card.
//! - `dpl-dev-fold view <image>… [--window <w>x<h>] [--screenshot <png>]`
//!   opens the card's picture viewer alone (R326); closing it prints the
//!   pinned notes as JSON. `--pin <x>,<y>,<words>` pins a note on the first
//!   picture before the first frame, for proofs, here and on `card`.
//! - `dpl-dev-fold permission` is Claude Code's `PermissionRequest` hook.

mod card;
mod mcp;
mod permission;
mod store;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: dpl-dev-fold mcp [--host claude|cursor] [--root <checkout>] | \
    card <round.json> [--window <w>x<h>] [--screenshot <png> [--shot-frame <n>]] | \
    view <image>... [--window <w>x<h>] [--screenshot <png>] [--pin <x>,<y>,<words>]... | \
    permission";

/// The flags that take a value, so `view` can tell its pictures from them.
const VALUED: [&str; 4] = ["--window", "--screenshot", "--shot-frame", "--pin"];

fn flag<'a>(arguments: &'a [String], name: &str) -> Option<&'a str> {
    arguments
        .iter()
        .position(|argument| argument == name)
        .and_then(|index| arguments.get(index + 1))
        .map(String::as_str)
}

/// Every value of a flag that may repeat.
fn flags<'a>(arguments: &'a [String], name: &str) -> Vec<&'a str> {
    arguments
        .windows(2)
        .filter(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
        .collect()
}

/// A proof's pinned note: `<x>,<y>,<words>` on the first picture, the
/// place as fractions from 0 to 1.
fn pin(text: &str) -> Result<dpl_grant::fold::PictureNote, String> {
    let mut parts = text.splitn(3, ',');
    let mut place = || {
        parts
            .next()
            .and_then(|part| part.trim().parse::<f32>().ok())
            .filter(|at| (0.0..=1.0).contains(at))
            .ok_or_else(|| format!("`{text}` is not <x>,<y>,<words> with x and y from 0 to 1"))
    };
    let (x, y) = (place()?, place()?);
    Ok(dpl_grant::fold::PictureNote {
        picture: 0,
        x,
        y,
        text: parts.next().unwrap_or_default().trim().to_owned(),
    })
}

/// `view`'s pictures: every argument after `view` that is not a flag or a
/// flag's value.
fn picture_files(arguments: &[String]) -> Vec<String> {
    let mut files = Vec::new();
    let mut rest = arguments.iter().skip(1);
    while let Some(argument) = rest.next() {
        if VALUED.contains(&argument.as_str()) {
            rest.next();
        } else {
            files.push(argument.clone());
        }
    }
    files
}

fn window_size(text: &str) -> Result<(f32, f32), String> {
    let (width, height) = text
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("`{text}` is not <width>x<height>"))?;
    let size = |part: &str| {
        part.parse::<f32>()
            .ok()
            .filter(|value| *value >= 320.0)
            .ok_or_else(|| format!("`{text}` is not <width>x<height>, each at least 320"))
    };
    Ok((size(width)?, size(height)?))
}

fn card_options(arguments: &[String]) -> Result<card::Options, String> {
    Ok(card::Options {
        window: flag(arguments, "--window").map(window_size).transpose()?,
        screenshot: flag(arguments, "--screenshot").map(PathBuf::from),
        shot_frame: flag(arguments, "--shot-frame")
            .map(|n| {
                n.parse()
                    .map_err(|_| format!("`{n}` is not a frame number"))
            })
            .transpose()?
            .unwrap_or(8),
        pins: flags(arguments, "--pin")
            .into_iter()
            .map(pin)
            .collect::<Result<_, _>>()?,
    })
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("mcp") => mcp::serve(
            flag(&arguments, "--host").unwrap_or("claude"),
            flag(&arguments, "--root").map(std::path::Path::new),
        ),
        Some("card") => match arguments.get(1) {
            Some(path) => {
                card_options(&arguments).and_then(|options| card::run(PathBuf::from(path), options))
            }
            None => Err(USAGE.to_owned()),
        },
        Some("view") => card_options(&arguments)
            .and_then(|options| card::view(picture_files(&arguments), options)),
        Some("permission") => {
            // Always exits cleanly: no decision printed means Claude asks
            // the operator itself.
            permission::run();
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dpl-dev-fold: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_sizes_parse_like_the_app() {
        assert_eq!(window_size("960x600"), Ok((960.0, 600.0)));
        assert_eq!(window_size("1280X800"), Ok((1280.0, 800.0)));
        assert!(window_size("960").is_err());
        assert!(window_size("10x10").is_err());
        let options = card_options(&[
            "card".to_owned(),
            "r.json".to_owned(),
            "--window".to_owned(),
            "800x500".to_owned(),
            "--screenshot".to_owned(),
            "s.png".to_owned(),
        ])
        .expect("options");
        assert_eq!(options.window, Some((800.0, 500.0)));
        assert_eq!(options.screenshot, Some(PathBuf::from("s.png")));
        assert_eq!(options.shot_frame, 8);
    }

    #[test]
    fn view_takes_its_pictures_and_its_pins() {
        let arguments: Vec<String> = [
            "view",
            "a.png",
            "--window",
            "900x600",
            "b.jpg",
            "--pin",
            "0.25,0.5,the gutter, too wide",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(picture_files(&arguments), ["a.png", "b.jpg"]);
        let options = card_options(&arguments).expect("options");
        assert_eq!(options.pins.len(), 1);
        assert_eq!(options.pins[0].text, "the gutter, too wide");
        assert!((options.pins[0].x - 0.25).abs() < 1e-6);
        assert!(pin("1.5,0.5,off").is_err());
        assert!(pin("0.5").is_err());
    }
}

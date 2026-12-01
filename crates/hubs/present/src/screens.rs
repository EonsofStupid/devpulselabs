//! The displays a show can go to (R314). They come from the system's
//! hardware, however they are attached (HDMI, wireless, anything the
//! system extends to), and nothing here names or hardcodes one. One display:
//! the show runs on it. Two: the operator is asked, and may tick "Remember
//! my answer" — kept per machine and per pair of displays. Three or more:
//! the operator picks.

use std::path::{Path, PathBuf};

/// One display, in the system's pixels and the system's order.
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    /// Its place in the system's list: what `ViewportBuilder::with_monitor`
    /// takes.
    pub index: usize,
    /// What it calls itself.
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl Display {
    /// "DELL U2720Q · 3840 × 2160".
    pub fn label(&self) -> String {
        format!("{} · {} × {}", self.name, self.width, self.height)
    }

    /// Who this display is, for remembering: its name and size. The
    /// system's own id can change between plugs; these do not.
    pub fn identity(&self) -> String {
        format!("{}|{}x{}", self.name, self.width, self.height)
    }

    fn contains(&self, x: f32, y: f32) -> bool {
        let (left, top) = (self.x as f32, self.y as f32);
        x >= left && y >= top && x < left + self.width as f32 && y < top + self.height as f32
    }
}

/// The displays the system reports right now.
pub fn system() -> Vec<Display> {
    dpl_engine_capture::list_monitors()
        .into_iter()
        .enumerate()
        .map(|(index, m)| Display {
            index,
            name: m.friendly_name,
            x: m.x,
            y: m.y,
            width: m.width,
            height: m.height,
            primary: m.is_primary,
        })
        .collect()
}

/// Harness only (`--displays`): a display list from words, so scenarios
/// prove one, two and three displays on a machine with one. Entries are
/// separated by `;`, each `Name:WxH@X,Y`, with a trailing `*` on the
/// primary: `Laptop:1920x1080@0,0*;Studio TV:3840x2160@1920,0`.
pub fn parse(spec: &str) -> Result<Vec<Display>, String> {
    let bad = |entry: &str| format!("--displays: {entry:?} is not Name:WxH@X,Y");
    spec.split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .enumerate()
        .map(|(index, entry)| {
            let (entry_body, primary) = match entry.strip_suffix('*') {
                Some(rest) => (rest, true),
                None => (entry, false),
            };
            let (name, geometry) = entry_body.rsplit_once(':').ok_or_else(|| bad(entry))?;
            let (size, at) = geometry.split_once('@').ok_or_else(|| bad(entry))?;
            let (width, height) = size.split_once('x').ok_or_else(|| bad(entry))?;
            let (x, y) = at.split_once(',').ok_or_else(|| bad(entry))?;
            Ok(Display {
                index,
                name: name.trim().to_owned(),
                x: x.trim().parse().map_err(|_| bad(entry))?,
                y: y.trim().parse().map_err(|_| bad(entry))?,
                width: width.trim().parse().map_err(|_| bad(entry))?,
                height: height.trim().parse().map_err(|_| bad(entry))?,
                primary,
            })
        })
        .collect()
}

/// The display holding the point `(x, y)`, in the system's pixels; else
/// the primary; else the first. An empty list answers 0.
pub fn display_at(displays: &[Display], x: f32, y: f32) -> usize {
    displays
        .iter()
        .position(|d| d.contains(x, y))
        .or_else(|| displays.iter().position(|d| d.primary))
        .unwrap_or(0)
}

/// Where a run goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Straight onto this display (an index into the list).
    Show(usize),
    /// Two displays and nothing remembered: ask, offering `other` first.
    Ask { here: usize, other: usize },
    /// Three or more: the operator picks.
    Pick { here: usize },
}

/// Decide where a run goes. `here` is the display the app's window is on;
/// `remembered` is the identity of the display the operator chose for
/// exactly this pair, if they ticked "Remember my answer".
pub fn decide(displays: &[Display], here: usize, remembered: Option<&str>) -> Decision {
    match displays.len() {
        0 => Decision::Show(0),
        1 => Decision::Show(0),
        2 => {
            let here = here.min(1);
            match remembered.and_then(|id| displays.iter().position(|d| d.identity() == id)) {
                Some(index) => Decision::Show(index),
                None => Decision::Ask {
                    here,
                    other: 1 - here,
                },
            }
        }
        _ => Decision::Pick { here },
    }
}

/// Where a running show belongs after the displays changed: its own display
/// if it is still there (wherever it now sits in the list), else the app's
/// display. The flag says the show had to come home.
pub fn follow(displays: &[Display], identity: &str, here: usize) -> (usize, bool) {
    match displays.iter().position(|d| d.identity() == identity) {
        Some(index) => (index, false),
        None => (here.min(displays.len().saturating_sub(1)), true),
    }
}

/// Which display a window landed on, from what the window can see of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// This display, and no other, matches.
    On(usize),
    /// Several displays match and nothing tells them apart.
    Ambiguous,
    /// No display matches what the window sees.
    Unknown,
}

/// Which display a full-screen window is on (R315): the one whose size is
/// the window's display size (system pixels, within 2), told apart by the
/// window's corner when the system reports one. On Linux, winit and xcap
/// number displays differently, so the show looks where it landed.
pub fn landed_on(displays: &[Display], size: [f32; 2], corner: Option<[f32; 2]>) -> Landing {
    let near = |a: f32, b: u32| (a - b as f32).abs() <= 2.0;
    let sized: Vec<usize> = displays
        .iter()
        .enumerate()
        .filter(|(_, d)| near(size[0], d.width) && near(size[1], d.height))
        .map(|(i, _)| i)
        .collect();
    match sized.as_slice() {
        [] => Landing::Unknown,
        [only] => Landing::On(*only),
        several => {
            let Some([x, y]) = corner else {
                return Landing::Ambiguous;
            };
            let at: Vec<usize> = several
                .iter()
                .copied()
                .filter(|&i| displays[i].contains(x + 1.0, y + 1.0))
                .collect();
            match at.as_slice() {
                [one] => Landing::On(*one),
                _ => Landing::Ambiguous,
            }
        }
    }
}

/// Where the remembered answers are kept: app state, per machine (R289).
pub fn answers_file() -> PathBuf {
    dpl_roots::userdata_root().join("present.json")
}

/// The pair's own key: both identities, in a fixed order.
fn pair_of(displays: &[Display]) -> Option<[String; 2]> {
    let [a, b] = displays else {
        return None;
    };
    let mut pair = [a.identity(), b.identity()];
    pair.sort();
    Some(pair)
}

/// The answer remembered on `machine` for exactly these two displays: the
/// identity of the display the show goes to. Any other pair, or any other
/// number of displays, has none.
pub fn remembered(file: &Path, machine: &str, displays: &[Display]) -> Option<String> {
    let pair = pair_of(displays)?;
    let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    let two = all.get(machine)?.get("twoScreens")?;
    let kept: Vec<&str> = two
        .get("pair")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    if kept != [pair[0].as_str(), pair[1].as_str()] {
        return None;
    }
    two.get("showOn")?.as_str().map(str::to_owned)
}

/// The name of the display remembered on `machine`, whatever the pair — the
/// words the Present page shows.
pub fn remembered_name(file: &Path, machine: &str) -> Option<String> {
    let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    all.get(machine)?
        .get("twoScreens")?
        .get("name")?
        .as_str()
        .map(str::to_owned)
}

/// Remember, on `machine`, that the show goes to `show_on` for this pair.
pub fn remember(
    file: &Path,
    machine: &str,
    displays: &[Display],
    show_on: &Display,
) -> Result<(), String> {
    let pair = pair_of(displays).ok_or("an answer is remembered for two displays only")?;
    let mut all = read_all(file);
    all[machine] = serde_json::json!({
        "twoScreens": {
            "pair": pair,
            "showOn": show_on.identity(),
            "name": show_on.name,
        }
    });
    write_all(file, &all)
}

/// Forget `machine`'s answer: the next run with two displays asks again.
pub fn forget(file: &Path, machine: &str) -> Result<(), String> {
    let mut all = read_all(file);
    if let Some(map) = all.as_object_mut() {
        map.remove(machine);
    }
    write_all(file, &all)
}

fn read_all(file: &Path) -> serde_json::Value {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_all(file: &Path, all: &serde_json::Value) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(all).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laptop_and_tv() -> Vec<Display> {
        parse("Laptop:1920x1080@0,0*;Studio TV:3840x2160@1920,0").unwrap()
    }

    #[test]
    fn a_display_list_reads_from_words() {
        let list = laptop_and_tv();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].name, "Studio TV");
        assert_eq!((list[1].x, list[1].width), (1920, 3840));
        assert!(list[0].primary && !list[1].primary);
        assert_eq!(list[1].index, 1);
        assert_eq!(list[1].label(), "Studio TV · 3840 × 2160");
        assert!(
            parse("TV 3840x2160").is_err(),
            "a malformed entry is refused"
        );
    }

    #[test]
    fn the_apps_display_is_the_one_holding_its_window() {
        let list = laptop_and_tv();
        assert_eq!(display_at(&list, 500.0, 500.0), 0);
        assert_eq!(display_at(&list, 2500.0, 300.0), 1);
        assert_eq!(display_at(&list, -9000.0, 0.0), 0, "nowhere: the primary");
        assert_eq!(display_at(&[], 0.0, 0.0), 0);
    }

    /// R314: one display runs there; two ask, offering the other first;
    /// three or more let the operator pick.
    #[test]
    fn one_runs_two_ask_three_pick() {
        let one = parse("Laptop:1920x1080@0,0*").unwrap();
        assert_eq!(decide(&one, 0, None), Decision::Show(0));
        assert_eq!(decide(&[], 0, None), Decision::Show(0));
        let two = laptop_and_tv();
        assert_eq!(decide(&two, 0, None), Decision::Ask { here: 0, other: 1 });
        assert_eq!(decide(&two, 1, None), Decision::Ask { here: 1, other: 0 });
        let three = parse("A:1920x1080@0,0*;B:1920x1080@1920,0;C:1280x720@3840,0").unwrap();
        assert_eq!(decide(&three, 2, None), Decision::Pick { here: 2 });
    }

    /// "Remember my answer" holds for that pair of displays only, on that
    /// machine only, and forgetting it asks again.
    #[test]
    fn a_remembered_answer_belongs_to_its_pair_and_machine() {
        let file = std::env::temp_dir()
            .join("dpl-present-tests")
            .join(format!("answers-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let two = laptop_and_tv();
        assert_eq!(remembered(&file, "LAPTOP", &two), None);
        remember(&file, "LAPTOP", &two, &two[1]).unwrap();
        let kept = remembered(&file, "LAPTOP", &two);
        assert_eq!(kept.as_deref(), Some("Studio TV|3840x2160"));
        assert_eq!(decide(&two, 0, kept.as_deref()), Decision::Show(1));
        assert_eq!(
            remembered_name(&file, "LAPTOP").as_deref(),
            Some("Studio TV")
        );
        // The same pair, listed the other way round, is the same pair.
        let swapped = parse("Studio TV:3840x2160@0,0*;Laptop:1920x1080@3840,0").unwrap();
        assert_eq!(remembered(&file, "LAPTOP", &swapped), kept);
        // A different pair, or another machine, asks.
        let other = parse("Laptop:1920x1080@0,0*;Projector:1280x720@1920,0").unwrap();
        assert_eq!(remembered(&file, "LAPTOP", &other), None);
        assert_eq!(remembered(&file, "STUDIO", &two), None);
        // Three displays never remember.
        let three = parse("A:1920x1080@0,0*;B:1920x1080@1920,0;C:1280x720@3840,0").unwrap();
        assert!(remember(&file, "LAPTOP", &three, &three[0]).is_err());
        forget(&file, "LAPTOP").unwrap();
        assert_eq!(remembered(&file, "LAPTOP", &two), None);
        let _ = std::fs::remove_file(&file);
    }

    /// R315: a full-screen window is on the display of its size; two of one
    /// size are told apart by the window's corner, or not at all.
    #[test]
    fn a_window_knows_which_display_it_landed_on() {
        let two = laptop_and_tv();
        assert_eq!(landed_on(&two, [3840.0, 2160.0], None), Landing::On(1));
        assert_eq!(
            landed_on(&two, [1920.0, 1081.0], Some([0.0, 0.0])),
            Landing::On(0)
        );
        assert_eq!(landed_on(&two, [800.0, 600.0], None), Landing::Unknown);
        let twins = parse("Left:1920x1080@0,0*;Right:1920x1080@1920,0").unwrap();
        assert_eq!(
            landed_on(&twins, [1920.0, 1080.0], Some([1920.0, 0.0])),
            Landing::On(1)
        );
        assert_eq!(
            landed_on(&twins, [1920.0, 1080.0], None),
            Landing::Ambiguous,
            "Wayland reports no corner: twins cannot be told apart"
        );
    }

    /// A show follows its display when the list reshuffles, and comes home
    /// to the app's display when its display goes away.
    #[test]
    fn a_show_follows_its_display_or_comes_home() {
        let two = laptop_and_tv();
        let tv = two[1].identity();
        assert_eq!(follow(&two, &tv, 0), (1, false));
        let reshuffled = parse("Studio TV:3840x2160@1920,0;Laptop:1920x1080@0,0*").unwrap();
        assert_eq!(follow(&reshuffled, &tv, 1), (0, false));
        let unplugged = parse("Laptop:1920x1080@0,0*").unwrap();
        assert_eq!(follow(&unplugged, &tv, 0), (0, true));
    }
}

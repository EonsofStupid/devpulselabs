//! Files, once (pass `files-once`): the system's own dialogs to open one
//! file, open several, save a copy as and choose a folder; show a file or
//! folder in the system's file manager; and the small rules every surface
//! shares (a folder's name, a place that is never written over). Every
//! surface uses this crate instead of typing paths or keeping a dialog of
//! its own.
//!
//! Ceiling: `egui` (to wake the window when the person has chosen),
//! `dpl-proc` (the file manager runs quietly), `rfd` (the dialogs), and for
//! the Browse panel (`browse`) `dpl-coldlight`, `egui-pilot-ai` and
//! `dpl-roots` (the library's locations).
//!
//! A dialog runs on its own thread, so the window keeps painting while the
//! person browses; its answer comes back over a channel. In the devtools
//! build (`pilot-answers`) `DPL_PICK_FOLDER` and `DPL_PICK_FILE` answer
//! instead, so a scenario can pick what the pilot could never reach inside
//! a system window. With `no-dialogs` (a dependent's tests) every dialog
//! closes unanswered.

pub mod browse;

use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// A kind of file a dialog offers, such as "Pictures" with `png` and `jpg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub label: &'static str,
    pub extensions: &'static [&'static str],
}

/// What a dialog is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    Folder,
    OpenFile,
    OpenFiles,
    /// Save a copy, suggesting `name`.
    SaveAs(String),
}

/// One dialog the person is answering.
pub struct FilePick {
    answer: mpsc::Receiver<Vec<PathBuf>>,
}

impl std::fmt::Debug for FilePick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FilePick")
    }
}

/// What the dialog said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// Still open.
    Waiting,
    /// The person chose these: one, or several from an open-many dialog.
    Chosen(Vec<PathBuf>),
    /// The person closed it without choosing.
    Cancelled,
}

impl Picked {
    /// The first chosen path, if any.
    pub fn first(&self) -> Option<&Path> {
        match self {
            Self::Chosen(paths) => paths.first().map(PathBuf::as_path),
            _ => None,
        }
    }
}

impl FilePick {
    /// Choose a folder.
    pub fn folder(title: &str, start: Option<&Path>, ctx: &egui::Context) -> Self {
        Self::ask(Ask::Folder, title, &[], start, ctx)
    }

    /// Open one file of the given kinds (any file when `kinds` is empty).
    pub fn open_file(
        title: &str,
        kinds: &[Kind],
        start: Option<&Path>,
        ctx: &egui::Context,
    ) -> Self {
        Self::ask(Ask::OpenFile, title, kinds, start, ctx)
    }

    /// Open several files at once.
    pub fn open_files(
        title: &str,
        kinds: &[Kind],
        start: Option<&Path>,
        ctx: &egui::Context,
    ) -> Self {
        Self::ask(Ask::OpenFiles, title, kinds, start, ctx)
    }

    /// Save a copy as: the person names the file and its place. The answer
    /// is where they chose; write it with [`unclaimed`] so nothing is ever
    /// written over.
    pub fn save_as(
        title: &str,
        name: &str,
        kinds: &[Kind],
        start: Option<&Path>,
        ctx: &egui::Context,
    ) -> Self {
        Self::ask(Ask::SaveAs(name.to_owned()), title, kinds, start, ctx)
    }

    /// A dialog that has already answered: a test's stand-in for the
    /// person (an empty list is "closed without choosing").
    pub fn answered(paths: Vec<PathBuf>) -> Self {
        let (send, answer) = mpsc::channel();
        let _ = send.send(paths);
        Self { answer }
    }

    fn ask(
        ask: Ask,
        title: &str,
        kinds: &[Kind],
        start: Option<&Path>,
        ctx: &egui::Context,
    ) -> Self {
        let (send, answer) = mpsc::channel();
        let title = title.to_owned();
        let kinds = kinds.to_vec();
        let start = start.map(Path::to_path_buf);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(choose(&ask, &title, &kinds, start.as_deref()));
            ctx.request_repaint();
        });
        Self { answer }
    }

    /// The dialog's answer, once it has one.
    pub fn poll(&self) -> Picked {
        match self.answer.try_recv() {
            Ok(paths) if paths.is_empty() => Picked::Cancelled,
            Ok(paths) => Picked::Chosen(paths),
            Err(mpsc::TryRecvError::Disconnected) => Picked::Cancelled,
            Err(mpsc::TryRecvError::Empty) => Picked::Waiting,
        }
    }
}

/// Ask the system. Empty means the person closed it without choosing.
fn choose(ask: &Ask, title: &str, kinds: &[Kind], start: Option<&Path>) -> Vec<PathBuf> {
    if cfg!(any(test, feature = "no-dialogs")) {
        return Vec::new();
    }
    #[cfg(feature = "pilot-answers")]
    {
        let name = match ask {
            Ask::Folder => "DPL_PICK_FOLDER",
            _ => "DPL_PICK_FILE",
        };
        if let Some(answer) = std::env::var_os(name) {
            return vec![PathBuf::from(answer)];
        }
    }
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(start) = start.filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(start);
    }
    for kind in kinds {
        dialog = dialog.add_filter(kind.label, kind.extensions);
    }
    match ask {
        Ask::Folder => dialog.pick_folder().into_iter().collect(),
        Ask::OpenFile => dialog.pick_file().into_iter().collect(),
        Ask::OpenFiles => dialog.pick_files().unwrap_or_default(),
        Ask::SaveAs(name) => dialog.set_file_name(name).save_file().into_iter().collect(),
    }
}

/// Show `path` in the system's file manager: a folder opens; a file opens
/// its folder with the file selected, where the system can.
pub fn reveal(path: &Path) -> Result<(), String> {
    use std::process::Command;
    #[cfg(windows)]
    let mut command = {
        let mut command = Command::new("explorer.exe");
        if path.is_file() {
            command.arg(format!("/select,{}", path.display()));
        } else {
            command.arg(path);
        }
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = Command::new("open");
        if path.is_file() {
            command.arg("-R");
        }
        command.arg(path);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = Command::new("xdg-open");
        command.arg(if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        });
        command
    };
    let mut child = dpl_proc::quiet(&mut command)
        .spawn()
        .map_err(|error| format!("the file manager didn't open: {error}"))?;
    // Reap it off the window's thread; the file manager outlives nothing.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// "video" / "image" / "audio" / "element" by extension; None = not
/// media we import. The element tier carries the operator's real pack
/// formats (2026-07-24 census): AE projects, Lottie, Motion Graphics
/// Templates, LUTs, AE/Premiere presets.
pub fn media_kind(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Some("video"),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => Some("image"),
        "wav" | "mp3" | "ogg" | "flac" | "m4a" | "aac" => Some("audio"),
        // Native Lottie (L2): rendered in-app. `.json` is ambiguous —
        // `import_file` content-sniffs it (Bodymovin only) so app JSON
        // (comp/guide/slide) is never imported as media.
        "lottie" | "json" => Some("lottie"),
        "aep" | "mogrt" | "cube" | "ffx" | "prfpset" => Some("element"),
        _ => None,
    }
}

/// A folder's own name, for naming what it holds after it; a drive's root
/// has none, so its path stands in.
pub fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| folder.display().to_string())
}

/// `path` if nothing is there yet, otherwise the first free numbered name
/// beside it (`intro (2).png`, `intro (3).png`…): a save never writes over
/// a file.
pub fn unclaimed(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem} ({n}){extension}")))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("dpl-files-{}-{nanos}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn media_kind_matrix_covers_the_ratified_extensions() {
        assert_eq!(media_kind(Path::new("a.mp4")), Some("video"));
        assert_eq!(media_kind(Path::new("a.MOV")), Some("video"));
        assert_eq!(media_kind(Path::new("b.JPG")), Some("image"));
        assert_eq!(media_kind(Path::new("b.webp")), Some("image"));
        assert_eq!(media_kind(Path::new("song.WAV")), Some("audio"));
        assert_eq!(media_kind(Path::new("song.mp3")), Some("audio"));
        assert_eq!(media_kind(Path::new("gig.aep")), Some("element"));
        assert_eq!(media_kind(Path::new("title.lottie")), Some("lottie"));
        assert_eq!(media_kind(Path::new("title.JSON")), Some("lottie"));
        assert_eq!(media_kind(Path::new("title.MOGRT")), Some("element"));
        assert_eq!(media_kind(Path::new("grade.cube")), Some("element"));
        assert_eq!(media_kind(Path::new("preset.ffx")), Some("element"));
        assert_eq!(media_kind(Path::new("preset.prfpset")), Some("element"));
        assert_eq!(media_kind(Path::new("c.txt")), None);
        assert_eq!(media_kind(Path::new("pack.zip")), None);
        assert_eq!(media_kind(Path::new("noext")), None);
    }

    #[test]
    fn a_folder_is_named_after_itself() {
        assert_eq!(
            folder_name(Path::new("D:/work/Spring course")),
            "Spring course"
        );
        assert_eq!(folder_name(Path::new("D:/work/lessons/")), "lessons");
        // A drive's root has no folder name; its path stands in.
        assert_eq!(folder_name(Path::new("E:\\")), "E:\\");
    }

    #[test]
    fn a_save_never_writes_over_a_file() {
        let dir = scratch("unclaimed");
        let first = dir.join("intro.png");
        assert_eq!(unclaimed(&first), first, "a free name is kept");
        std::fs::write(&first, b"one").unwrap();
        let second = unclaimed(&first);
        assert_eq!(second, dir.join("intro (2).png"));
        std::fs::write(&second, b"two").unwrap();
        assert_eq!(unclaimed(&first), dir.join("intro (3).png"));
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        let bare = dir.join("notes");
        std::fs::write(&bare, b"x").unwrap();
        assert_eq!(unclaimed(&bare), dir.join("notes (2)"));
    }

    #[test]
    fn a_test_never_opens_a_dialog() {
        let ctx = egui::Context::default();
        let pick = FilePick::open_files("Open", &[], None, &ctx);
        let mut answer = pick.poll();
        for _ in 0..500 {
            if answer != Picked::Waiting {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            answer = pick.poll();
        }
        assert_eq!(answer, Picked::Cancelled);
    }

    #[test]
    fn an_answered_pick_says_what_was_chosen() {
        let chosen = PathBuf::from("D:/work/a.png");
        let pick = FilePick::answered(vec![chosen.clone()]);
        let answer = pick.poll();
        assert_eq!(answer.first(), Some(chosen.as_path()));
        assert_eq!(FilePick::answered(Vec::new()).poll(), Picked::Cancelled);
    }
}

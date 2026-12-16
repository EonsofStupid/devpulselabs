//! The system's own folder browser (`open-and-browse`, #386 step 1).
//!
//! It opens on its own thread, so the window keeps painting while the
//! person browses; the answer comes back over a channel. In the devtools
//! build `DPL_PICK_FOLDER` answers instead of the dialog, so a scenario can
//! pick a folder the pilot could never reach inside a system window.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// One folder being chosen.
pub struct FolderPick {
    answer: mpsc::Receiver<Option<PathBuf>>,
}

/// What the browser said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// Still open.
    Waiting,
    /// The person chose this folder.
    Folder(PathBuf),
    /// The person closed it without choosing.
    Cancelled,
}

impl FolderPick {
    /// Open the browser titled `title`, starting in `start` when that folder
    /// exists.
    pub fn open(title: &str, start: Option<&Path>, ctx: &egui::Context) -> Self {
        let (send, answer) = mpsc::channel();
        let title = title.to_owned();
        let start = start.map(Path::to_path_buf);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(choose(&title, start.as_deref()));
            ctx.request_repaint();
        });
        Self { answer }
    }

    /// The browser's answer, once it has one.
    pub fn poll(&self) -> Picked {
        match self.answer.try_recv() {
            Ok(Some(folder)) => Picked::Folder(folder),
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => Picked::Cancelled,
            Err(mpsc::TryRecvError::Empty) => Picked::Waiting,
        }
    }

    /// A browser that has already answered: a test's stand-in for the
    /// person choosing.
    #[cfg(test)]
    pub fn answered(folder: Option<PathBuf>) -> Self {
        let (send, answer) = mpsc::channel();
        let _ = send.send(folder);
        Self { answer }
    }
}

/// A unit test never opens a system window on the desk: its browser closes
/// at once, unanswered. Tests answer with [`FolderPick::answered`].
#[cfg(test)]
fn choose(_title: &str, _start: Option<&Path>) -> Option<PathBuf> {
    None
}

#[cfg(not(test))]
fn choose(title: &str, start: Option<&Path>) -> Option<PathBuf> {
    #[cfg(feature = "eguipilotai-devtools")]
    if let Some(folder) = std::env::var_os("DPL_PICK_FOLDER") {
        return Some(PathBuf::from(folder));
    }
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if let Some(start) = start.filter(|folder| folder.is_dir()) {
        dialog = dialog.set_directory(start);
    }
    dialog.pick_folder()
}

/// A folder's own name, for naming what it holds after it.
pub fn folder_name(folder: &Path) -> String {
    folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| folder.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

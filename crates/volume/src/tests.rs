use super::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn scratch() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "dpl-volume-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

/// The same folder, however each side spells it (short names, case).
#[cfg(windows)]
fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

#[test]
fn the_whole_drive_is_read_from_the_mount_table_escapes_and_all() {
    let table = "\
22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw
40 22 8:17 /photos /srv/photos rw,relatime shared:9 - ext4 /dev/sdb1 rw
41 22 8:17 / /media/me/My\\040Drive rw,relatime shared:10 - ext4 /dev/sdb1 rw
42 22 8:17 / /media/me/My\\040Drive/again rw,relatime shared:11 - ext4 /dev/sdb1 rw
";
    assert_eq!(mount_in(table, 8, 1), Some(PathBuf::from("/")));
    assert_eq!(
        mount_in(table, 8, 17),
        Some(PathBuf::from("/media/me/My Drive")),
        "the whole filesystem, not a bind of one folder, and the shallowest"
    );
    assert_eq!(mount_in(table, 8, 33), None, "a drive that isn't attached");
    assert_eq!(mount_path(r"a\011b\134c"), PathBuf::from("a\tb\\c"));
}

#[test]
fn trash_and_system_folders_are_never_taken() {
    // `/` separates folders on every OS; `\` only on Windows.
    for path in [
        "/media/me/USB/$RECYCLE.BIN/S-1-5-21/$R0ABC12/videos",
        "/media/me/USB/.Trash-1000/files/videos",
        "/Volumes/USB/.Trashes/501/videos",
        "/home/me/.local/share/Trash/files/videos",
        "/media/me/USB/System Volume Information/videos",
    ] {
        assert!(in_trash(Path::new(path)), "{path}");
    }
    #[cfg(windows)]
    for path in [
        r"D:\$Recycle.Bin\S-1-5-21\$R0ABC12\videos",
        r"E:\System Volume Information\videos",
    ] {
        assert!(in_trash(Path::new(path)), "{path}");
    }
    for path in [
        r"D:\webwork\videos",
        "/media/me/USB/videos",
        "/home/me/share/trash",
    ] {
        assert!(!in_trash(Path::new(path)), "{path}");
    }
}

#[test]
fn the_search_looks_nearest_first_and_stops_at_its_budget() {
    let base = scratch();
    let old = base.join("work/packs/videos");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    let moved = base.join("work/archive/2026/videos-old");
    fs::create_dir_all(&moved).unwrap();
    fs::write(moved.join("clip.mp4"), b"clip").unwrap();
    fs::create_dir_all(base.join("work/$Recycle.Bin/videos")).unwrap();
    fs::write(base.join("work/$Recycle.Bin/videos/clip.mp4"), b"clip").unwrap();

    let holds = |dir: &Path| dir.join("clip.mp4").is_file();
    let found = search(&base.join("work/packs"), 1_000, holds).unwrap();
    assert_eq!(found, moved, "found from where it was, never in the bin");
    assert_eq!(search(&base.join("work/packs"), 2, holds), None);
    assert_eq!(search(&base.join("nowhere"), 1_000, holds), None);

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&moved, base.join("work/packs/link")).unwrap();
        let mut visited = Vec::new();
        search(&base.join("work/packs"), 1_000, |dir| {
            visited.push(dir.to_path_buf());
            false
        });
        assert!(
            !visited
                .iter()
                .any(|dir| dir.starts_with(base.join("work/packs/link"))),
            "a link is never followed"
        );
    }
}

/// Windows: the drive keeps its serial and the folder its file ID through a
/// rename and a move on that drive, so it is opened where it went.
#[cfg(windows)]
#[test]
fn a_folder_is_found_by_its_identity_after_a_rename_and_a_move() {
    let base = scratch();
    let folder = base.join("drive/videos");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("clip.mp4"), b"clip").unwrap();
    let id = identify(&folder).expect("an NTFS folder has an identity");
    assert!(same(&find(&id).unwrap(), &folder));
    let root = mount_of(&id.volume).expect("the drive is mounted under a letter");
    assert!(fs::canonicalize(&folder)
        .unwrap()
        .starts_with(fs::canonicalize(&root).unwrap()));

    let moved = base.join("elsewhere/deeper/videos-renamed");
    fs::create_dir_all(moved.parent().unwrap()).unwrap();
    fs::rename(&folder, &moved).unwrap();
    assert!(same(&find(&id).unwrap(), &moved));
    assert!(Probe::new(&id).is(&moved));
    assert!(!Probe::new(&id).is(&base));
    assert_eq!(identify(&moved), Some(id.clone()), "the same folder");

    fs::remove_dir_all(&moved).unwrap();
    assert_eq!(find(&id), None, "a folder deleted for good is gone");
    assert_eq!(identify(&moved), None);
}

/// Linux: a folder keeps its inode through a rename and a move on its drive,
/// so the search finds it with a probe.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_is_known_by_its_inode_after_a_rename_and_a_move() {
    use std::os::unix::fs::MetadataExt;
    let base = scratch();
    let folder = base.join("drive/videos");
    fs::create_dir_all(&folder).unwrap();
    let meta = fs::metadata(&folder).unwrap();
    let probe = Probe::inode(meta.dev(), meta.ino());
    let moved = base.join("drive/archive/videos-renamed");
    fs::create_dir_all(moved.parent().unwrap()).unwrap();
    fs::rename(&folder, &moved).unwrap();
    assert!(probe.is(&moved));
    assert!(!probe.is(&base));
    let found = search(&base.join("drive"), 1_000, |dir| probe.is(dir)).unwrap();
    assert_eq!(found, moved);
}

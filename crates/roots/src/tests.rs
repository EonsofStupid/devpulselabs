use super::*;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn scratch() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "dpl-roots-{}-{}-{}",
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

fn program(base: &Path, name: &str) -> PathBuf {
    let program = base.join(name);
    fs::create_dir_all(&program).unwrap();
    program
}

fn imported(program: &Path) -> Layout {
    setup_at(
        program,
        &program.join("library"),
        Mode::Imported,
        "My library",
    )
    .unwrap()
}

#[test]
fn no_config_means_choice_and_creates_nothing() {
    let root = scratch();
    // Parent and current-directory content are deliberately present decoys.
    fs::create_dir(root.join("content")).unwrap();
    let exe = program(&root, "program");
    let roots = Roots::open(&exe, None, None);
    assert_eq!(roots.state(), &State::Unconfigured);
    assert!(roots.layout().is_err());
    assert_eq!(fs::read_dir(&exe).unwrap().count(), 0);
}

#[test]
fn imported_round_trip_has_the_final_layout() {
    let root = scratch();
    let layout = imported(&root);
    let marker = read_marker(&layout.library).unwrap();
    assert_eq!(marker.v, 1);
    assert_eq!(marker.label, "My library");
    assert!(marker.id.as_str().starts_with("library-"));
    let config = disk::read_config(&root).unwrap();
    assert_eq!(config.id, marker.id);
    assert_eq!(config.mode, Mode::Imported);
    assert_eq!(config.last_path, None);
    assert_eq!(layout.content, root.join("library/accounts/me/content"));
    assert_eq!(layout.temp, root.join("library/common/temp"));
    assert_eq!(layout.ai, root.join("library/accounts/me/.userdata/.ai"));
    let mut roots = Roots::open(&root, None, None);
    assert_eq!(roots.layout().unwrap(), layout);
    assert_eq!(roots.ensure_rings().unwrap(), layout);
    assert_eq!(roots.ensure_rings().unwrap(), layout);
    assert!(fs::read_to_string(layout.userdata.join("README.txt"))
        .unwrap()
        .contains("safe to delete"));
}

#[test]
fn imported_config_moves_with_its_program() {
    let root = scratch();
    let first = program(&root, "first");
    let layout = imported(&first);
    let second = program(&root, "second");
    imported(&second);
    fs::copy(first.join(CONFIG_FILE), second.join(CONFIG_FILE)).unwrap();
    fs::copy(
        layout.library.join(MARKER_FILE),
        second.join("library").join(MARKER_FILE),
    )
    .unwrap();
    assert_eq!(
        Roots::open(&second, None, None).layout().unwrap().library,
        second.join("library")
    );
}

#[test]
fn staging_is_read_only_for_library_and_never_clobbers_config() {
    let base = scratch();
    let source = program(&base, "source");
    let layout = imported(&source);
    let target = program(&base, "target");
    let before = fs::read(layout.library.join(MARKER_FILE)).unwrap();
    stage_roots(&target, &layout.library).unwrap();
    let config = fs::read(target.join(CONFIG_FILE)).unwrap();
    assert_eq!(Roots::open(&target, None, None).layout().unwrap(), layout);
    assert_eq!(disk::read_config(&target).unwrap().mode, Mode::Linked);
    assert!(stage_roots(&target, &layout.library).is_err());
    assert_eq!(fs::read(target.join(CONFIG_FILE)).unwrap(), config);
    assert_eq!(fs::read(layout.library.join(MARKER_FILE)).unwrap(), before);
}

#[test]
fn legacy_unmarked_content_is_not_adopted_or_modified() {
    let base = scratch();
    let exe = program(&base, "program");
    let legacy = program(&base, "legacy");
    fs::write(legacy.join("my-video.mp4"), b"precious").unwrap();
    assert!(setup_at(&exe, &legacy, Mode::Linked, "Drive").is_err());
    assert!(stage_roots(&exe, &legacy).is_err());
    assert_eq!(fs::read_dir(&legacy).unwrap().count(), 1);
    assert_eq!(fs::read(legacy.join("my-video.mp4")).unwrap(), b"precious");
    assert!(!exe.join(CONFIG_FILE).exists());
}

#[test]
fn unavailable_linked_library_never_creates_a_replacement() {
    let base = scratch();
    let exe = program(&base, "program");
    let source = program(&base, "source");
    let source_layout = imported(&source);
    let marker = read_marker(&source_layout.library).unwrap();
    let missing = base.join("unplugged/library");
    disk::create_config(
        &exe,
        &Config {
            v: 1,
            mode: Mode::Linked,
            id: marker.id,
            label: marker.label,
            account: AccountId::default(),
            last_path: Some(missing.clone()),
        },
    )
    .unwrap();
    let mut roots = Roots::open(&exe, None, None);
    assert!(matches!(roots.state(), State::Disconnected { .. }));
    assert!(roots.ensure_rings().is_err());
    assert!(!missing.exists());
    assert!(!exe.join("library").exists());
    assert!(!exe.join("content").exists());
}

#[test]
fn wrong_identity_at_remembered_path_is_refused() {
    let base = scratch();
    let exe = program(&base, "program");
    let layout = imported(&exe);
    let mut marker = read_marker(&layout.library).unwrap();
    marker.id = LibraryId::parse("another-library").unwrap();
    fs::write(
        layout.library.join(MARKER_FILE),
        serde_json::to_vec(&marker).unwrap(),
    )
    .unwrap();
    let roots = Roots::open(&exe, None, None);
    assert!(roots.layout().unwrap_err().contains("different library"));
}

#[test]
fn marker_loss_transitions_handle_to_disconnected_before_creation() {
    let base = scratch();
    let layout = imported(&base);
    let mut roots = Roots::open(&base, None, None);
    fs::write(layout.library.join(MARKER_FILE), b"invalid marker").unwrap();
    assert!(roots.ensure_rings().is_err());
    assert!(matches!(roots.state(), State::Disconnected { .. }));
    assert!(roots.layout().is_err());
}

#[test]
fn exact_candidates_find_a_different_drive_and_reject_duplicate_identities() {
    let base = scratch();
    let exe = program(&base, "program");
    let a = program(&base, "drive-a");
    let b = program(&base, "drive-b");
    let c = program(&base, "drive-c");
    let layout_b = imported(&b);
    let layout_c = imported(&c);
    let marker = read_marker(&layout_b.library).unwrap();
    fs::copy(
        layout_b.library.join(MARKER_FILE),
        layout_c.library.join(MARKER_FILE),
    )
    .unwrap();
    disk::create_config(
        &exe,
        &Config {
            v: 1,
            mode: Mode::Linked,
            id: marker.id,
            label: marker.label,
            account: AccountId::default(),
            last_path: Some(a.join("library")),
        },
    )
    .unwrap();
    let mut roots = Roots::open(&exe, None, None);
    let paths = candidates_on_roots(&a.join("library"), &a, std::slice::from_ref(&b));
    assert_eq!(
        roots.refresh_with_candidates(&paths).unwrap().library,
        layout_b.library
    );
    let paths = candidates_on_roots(&a.join("library"), &a, &[b, c]);
    assert!(roots
        .refresh_with_candidates(&paths)
        .unwrap_err()
        .contains("More than one"));
    assert!(matches!(roots.state(), State::Disconnected { .. }));
    assert!(!a.join("library").exists());
}

#[test]
fn duplicate_candidate_paths_do_not_create_false_ambiguity() {
    let base = scratch();
    let exe = program(&base, "program");
    let source = program(&base, "source");
    let layout = imported(&source);
    stage_roots(&exe, &layout.library).unwrap();
    let mut roots = Roots::open(&exe, None, None);
    assert!(roots
        .refresh_with_candidates(&[layout.library.clone(), layout.library.clone()])
        .is_ok());
}

#[test]
fn corrupt_and_future_config_never_create_data() {
    for text in [
        "not toml = [",
        "v = 99\nmode = 'imported'\nid = 'library-test'\nlabel = 'Future'\n",
    ] {
        let base = scratch();
        fs::write(base.join(CONFIG_FILE), text).unwrap();
        let roots = Roots::open(&base, None, None);
        assert!(matches!(roots.state(), State::Disconnected { .. }));
        assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
    }
}

#[test]
fn future_marker_and_traversal_account_are_rejected() {
    let base = scratch();
    let layout = imported(&base);
    let mut marker = read_marker(&layout.library).unwrap();
    marker.v = 2;
    fs::write(
        layout.library.join(MARKER_FILE),
        serde_json::to_vec(&marker).unwrap(),
    )
    .unwrap();
    assert!(Roots::open(&base, None, None)
        .layout()
        .unwrap_err()
        .contains("schema 2"));
    for id in ["", "../escape", "a/b", "a\\b", "..", "CON", "nul", "x:"] {
        assert!(AccountId::parse(id).is_err(), "{id}");
        assert!(serde_json::from_str::<AccountId>(&format!("{id:?}")).is_err());
    }
}

#[test]
fn cli_overrides_env_and_does_not_touch_config() {
    let base = scratch();
    let args = vec![
        OsString::from("--content-root"),
        OsString::from("scratch/content"),
    ];
    let overrides = parse_overrides(
        &args,
        Some("wrong".into()),
        Some("scratch/work".into()),
        Some("scratch/state".into()),
        &base,
    )
    .unwrap()
    .unwrap();
    let roots = Roots::open(&base, Some(overrides), None);
    let layout = roots.layout().unwrap();
    assert_eq!(layout.content, base.join("scratch/content"));
    assert_eq!(layout.assets, base.join("scratch/work"));
    assert_eq!(layout.userdata, base.join("scratch/state"));
    assert_eq!(layout.temp, base.join("scratch/common/temp"));
    assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
}

#[test]
fn malformed_cli_never_falls_back_to_environment() {
    let base = scratch();
    for args in [
        vec!["--content-root"],
        vec!["--content-root="],
        vec!["--content-root", "--screenshot"],
        vec!["--content-root=a", "--content-root=b"],
    ] {
        assert!(parse_overrides(
            &args.iter().map(OsString::from).collect::<Vec<_>>(),
            Some("env".into()),
            None,
            None,
            &base
        )
        .is_err());
    }
    assert!(parse_overrides(&[], None, Some("assets".into()), None, &base).is_err());
    assert!(parse_overrides(&[], Some("".into()), None, None, &base).is_err());
}

#[test]
fn existing_configuration_prevents_setup_writes_anywhere() {
    let base = scratch();
    imported(&base);
    let elsewhere = base.join("another-library");
    assert!(setup_at(&base, &elsewhere, Mode::Linked, "Another").is_err());
    assert!(!elsewhere.exists());
}

#[test]
fn asset_resolution_uses_the_selected_library_and_program_only() {
    let base = scratch();
    let exe = program(&base, "program");
    let layout = imported(&exe);
    fs::create_dir(layout.content.join("inbox")).unwrap();
    fs::write(layout.content.join("inbox/clip.mp4"), b"library").unwrap();
    fs::write(layout.assets.join("working.mp4"), b"working").unwrap();
    fs::write(exe.join("shipped.mp4"), b"shipped").unwrap();
    fs::write(base.join("parent-only.mp4"), b"wrong").unwrap();
    let roots = Roots::open(&exe, None, None);
    assert_eq!(
        roots.locate_asset("inbox/clip.mp4"),
        Some(layout.content.join("inbox/clip.mp4"))
    );
    assert_eq!(
        roots.locate_asset("assets/working.mp4"),
        Some(layout.assets.join("working.mp4"))
    );
    assert_eq!(
        roots.locate_asset("shipped.mp4"),
        Some(exe.join("shipped.mp4"))
    );
    assert_eq!(roots.locate_asset("parent-only.mp4"), None);
    assert_eq!(roots.locate_asset("../parent-only.mp4"), None);
}

#[test]
fn relative_config_path_is_executable_relative() {
    let base = scratch();
    let exe = program(&base, "program");
    let source = program(&base, "source");
    let layout = imported(&source);
    let marker = read_marker(&layout.library).unwrap();
    disk::create_config(
        &exe,
        &Config {
            v: 1,
            mode: Mode::Linked,
            id: marker.id,
            label: marker.label,
            account: AccountId::default(),
            last_path: Some("../source/library".into()),
        },
    )
    .unwrap();
    assert_eq!(
        Roots::open(&exe, None, None).layout().unwrap().library,
        layout.library
    );
}

#[test]
fn a_missing_account_does_not_become_an_empty_library() {
    let base = scratch();
    let layout = imported(&base);
    let mut config = disk::read_config(&base).unwrap();
    config.account = AccountId::parse("missing").unwrap();
    fs::write(base.join(CONFIG_FILE), toml::to_string(&config).unwrap()).unwrap();
    let mut roots = Roots::open(&base, None, None);
    assert!(roots.ensure_rings().is_err());
    assert!(!layout.library.join("accounts/missing").exists());
}

#[cfg(unix)]
#[test]
fn symlinked_account_state_is_refused() {
    let base = scratch();
    let layout = imported(&base);
    let outside = program(&base, "outside");
    let alias = layout.library.join("accounts/alias");
    std::os::unix::fs::symlink(&outside, &alias).unwrap();
    let mut config = disk::read_config(&base).unwrap();
    config.account = AccountId::parse("alias").unwrap();
    fs::write(base.join(CONFIG_FILE), toml::to_string(&config).unwrap()).unwrap();
    assert!(Roots::open(&base, None, None).layout().is_err());
    assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
}

#[test]
fn setup_cannot_turn_the_configuration_path_into_a_library_folder() {
    let base = scratch();
    for selected in [
        base.join(CONFIG_FILE),
        base.join(CONFIG_FILE).join("library"),
    ] {
        assert!(setup_at(&base, &selected, Mode::Linked, "Wrong place").is_err());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
    }
    #[cfg(windows)]
    {
        let selected = base.join("ROOTS.TOML/library");
        assert!(setup_at(&base, &selected, Mode::Linked, "Wrong place").is_err());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 0);
    }
}

#[test]
fn existing_files_in_ring_paths_prevent_publishing_configuration() {
    for bad_ring in [
        "accounts/me/content",
        "accounts/me/.userdata/profiles",
        "common/temp",
        "common",
    ] {
        let base = scratch();
        let source = program(&base, "source");
        let source_layout = imported(&source);
        let library = program(&base, "library");
        fs::create_dir_all(library.join("accounts/me")).unwrap();
        fs::copy(
            source_layout.library.join(MARKER_FILE),
            library.join(MARKER_FILE),
        )
        .unwrap();
        fs::copy(
            source_layout.library.join("accounts/me/account.json"),
            library.join("accounts/me/account.json"),
        )
        .unwrap();
        let invalid = library.join(bad_ring);
        fs::create_dir_all(invalid.parent().unwrap()).unwrap();
        fs::write(&invalid, b"existing material").unwrap();
        let staged = program(&base, "staged");
        assert!(stage_roots(&staged, &library).is_err(), "{bad_ring}");
        assert!(!staged.join(CONFIG_FILE).exists());
        let selected = program(&base, "selected");
        assert!(
            setup_at(&selected, &library, Mode::Linked, "Existing library").is_err(),
            "{bad_ring}"
        );
        assert!(!selected.join(CONFIG_FILE).exists());
        assert_eq!(fs::read(&invalid).unwrap(), b"existing material");
    }
}

/// Every file under `dir`, as (relative path, bytes): a tree's full content.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn visit(base: &Path, dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).unwrap().to_path_buf();
                out.push((rel, fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    visit(dir, dir, &mut out);
    out.sort();
    out
}

/// Today's three rings with a little of everything, including an empty folder.
fn legacy(base: &Path, name: &str) -> PathBuf {
    let source = program(base, name);
    fs::create_dir_all(source.join("content/library/slides")).unwrap();
    fs::write(source.join("content/library/slides/one.json"), b"{\"v\":3}").unwrap();
    fs::write(
        source.join("content/composer-state.json"),
        vec![7u8; 200_000],
    )
    .unwrap();
    fs::create_dir_all(source.join("content/inbox")).unwrap();
    fs::create_dir_all(source.join("assets/captures")).unwrap();
    fs::write(source.join("assets/captures/shot.png"), b"png").unwrap();
    fs::create_dir_all(source.join(".userdata/profiles")).unwrap();
    fs::write(source.join(".userdata/index.db"), b"index").unwrap();
    source
}

#[test]
fn a_build_attunes_to_its_project_and_nothing_else_does() {
    let base = scratch();
    let project = program(&base, "project");
    fs::write(project.join("Cargo.toml"), b"[workspace]\n").unwrap();
    let release = program(&project, "target/release");
    assert_eq!(project_of_build(&release), Some(project.clone()));
    assert_eq!(
        project_of_build(&program(&project, "target/debug")),
        Some(project.clone())
    );
    // Test binaries, other folder names and a missing manifest stay put.
    assert_eq!(
        project_of_build(&program(&project, "target/release/deps")),
        None
    );
    assert_eq!(project_of_build(&program(&project, "build/release")), None);
    let bare = program(&base, "bare");
    assert_eq!(project_of_build(&program(&bare, "target/release")), None);
    assert_eq!(project_of_build(&program(&base, "portable")), None);
}

#[test]
fn the_plan_counts_each_ring_and_writes_nothing() {
    let base = scratch();
    let source = legacy(&base, "source");
    let before = snapshot(&source);
    let library = base.join("library");
    let plan = plan_move(&source, &library).unwrap();
    let rings: Vec<_> = plan
        .items
        .iter()
        .map(|item| (item.ring, item.files))
        .collect();
    assert_eq!(rings, [("content", 2), ("assets", 1), (".userdata", 1)]);
    assert_eq!(plan.files(), 4);
    assert_eq!(plan.bytes(), 7 + 200_000 + 3 + 5);
    assert_eq!(plan.items[0].to, library.join("accounts/me/content"));
    assert_eq!(plan.items[2].to, library.join("accounts/me/.userdata"));
    assert!(!library.exists());
    assert_eq!(snapshot(&source), before);
}

#[test]
fn the_plan_refuses_a_busy_or_nested_library_and_an_empty_source() {
    let base = scratch();
    let source = legacy(&base, "source");
    let busy = program(&base, "busy");
    fs::write(busy.join("notes.txt"), b"mine").unwrap();
    assert!(plan_move(&source, &busy)
        .unwrap_err()
        .contains("already holds files"));
    assert!(plan_move(&source, &source.join("content/library"))
        .unwrap_err()
        .contains("can't go inside"));
    assert!(plan_move(&source, &source)
        .unwrap_err()
        .contains("inside the folder you chose"));
    assert!(plan_move(&source, Path::new("relative")).is_err());
    let empty = program(&base, "empty");
    assert!(plan_move(&empty, &base.join("lib"))
        .unwrap_err()
        .contains("no content, assets or .userdata"));
    assert_eq!(fs::read(busy.join("notes.txt")).unwrap(), b"mine");
}

#[test]
fn bringing_in_copies_exactly_publishes_last_and_leaves_the_source() {
    let base = scratch();
    let source = legacy(&base, "source");
    let before = snapshot(&source);
    let exe = program(&base, "program");
    let library = base.join("library");
    let progress = MoveProgress::default();
    let layout = migrate::move_in(
        &exe,
        &source,
        &library,
        "My library",
        &progress,
        Publish::New,
    )
    .unwrap();
    assert_eq!(snapshot(&source), before, "the source is only read");
    assert_eq!(snapshot(&layout.content), snapshot(&source.join("content")));
    assert_eq!(snapshot(&layout.assets), snapshot(&source.join("assets")));
    assert_eq!(
        snapshot(&layout.userdata),
        snapshot(&source.join(".userdata"))
    );
    assert!(
        layout.content.join("inbox").is_dir(),
        "empty folders come too"
    );
    assert_eq!(progress.copied_files.load(Ordering::Relaxed), 4);
    assert_eq!(progress.checked_files.load(Ordering::Relaxed), 4);
    let marker = read_marker(&library).unwrap();
    let config = disk::read_config(&exe).unwrap();
    assert_eq!((config.mode, config.id), (Mode::Linked, marker.id));
    let roots = Roots::open(&exe, None, None);
    assert_eq!(
        roots.layout().unwrap().content,
        library.join("accounts/me/content")
    );
}

#[test]
fn bringing_in_beside_the_program_is_imported() {
    let base = scratch();
    let exe = legacy(&base, "program");
    let layout = migrate::move_in(
        &exe,
        &exe,
        &exe.join("library"),
        "My library",
        &MoveProgress::default(),
        Publish::New,
    )
    .unwrap();
    assert_eq!(disk::read_config(&exe).unwrap().mode, Mode::Imported);
    assert_eq!(snapshot(&layout.content), snapshot(&exe.join("content")));
}

#[test]
fn bringing_in_never_replaces_a_configuration() {
    let base = scratch();
    let source = legacy(&base, "source");
    let exe = program(&base, "program");
    fs::write(exe.join(CONFIG_FILE), b"mine").unwrap();
    let library = base.join("library");
    let error = migrate::move_in(
        &exe,
        &source,
        &library,
        "L",
        &MoveProgress::default(),
        Publish::New,
    );
    assert!(error.is_err());
    assert!(!library.exists());
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), b"mine");
}

/// A file another program holds open without sharing fails the copy; the
/// move then removes what it made and the source is as it was.
#[cfg(windows)]
#[test]
fn a_failed_move_removes_what_it_made() {
    use std::os::windows::fs::OpenOptionsExt;
    for pre_made in [false, true] {
        let base = scratch();
        let source = legacy(&base, "source");
        let before = snapshot(&source);
        let exe = program(&base, "program");
        let library = base.join("library");
        if pre_made {
            fs::create_dir(&library).unwrap();
        }
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(source.join("assets/captures/shot.png"))
            .unwrap();
        let error = migrate::move_in(
            &exe,
            &source,
            &library,
            "L",
            &MoveProgress::default(),
            Publish::New,
        )
        .unwrap_err();
        drop(held);
        assert!(error.contains("Nothing was changed"), "{error}");
        assert_eq!(library.exists(), pre_made);
        if pre_made {
            assert_eq!(fs::read_dir(&library).unwrap().count(), 0);
        }
        assert!(!exe.join(CONFIG_FILE).exists());
        assert_eq!(snapshot(&source), before);
    }
}

/// `exe` linked to the library at `last`, as a moved drive leaves it.
fn linked_to(exe: &Path, library: &Path, last: &Path) {
    let marker = read_marker(library).unwrap();
    disk::create_config(
        exe,
        &Config {
            v: 1,
            mode: Mode::Linked,
            id: marker.id,
            label: marker.label,
            account: AccountId::default(),
            last_path: Some(last.to_path_buf()),
        },
    )
    .unwrap();
}

#[test]
fn a_linked_library_found_on_another_drive_is_remembered() {
    let base = scratch();
    let exe = program(&base, "program");
    let moved = imported(&program(&base, "drive-b")).library;
    let gone = base.join("drive-a/library");
    linked_to(&exe, &moved, &gone);
    let mut roots = Roots::open(&exe, None, None);
    assert!(matches!(roots.state(), State::Disconnected { .. }));
    assert_eq!(
        roots.remember(),
        Ok(false),
        "nothing found, nothing written"
    );
    assert_eq!(disk::read_config(&exe).unwrap().last_path, Some(gone));
    roots
        .refresh_with_candidates(std::slice::from_ref(&moved))
        .unwrap();
    assert_eq!(roots.remember(), Ok(true));
    assert_eq!(roots.remember(), Ok(false), "written once");
    assert_eq!(
        disk::read_config(&exe).unwrap().last_path,
        Some(moved.clone())
    );
    assert!(!exe.join("roots.toml.new").exists());
    assert_eq!(
        Roots::open(&exe, None, None).layout().unwrap().library,
        moved
    );
}

#[test]
fn an_imported_library_and_a_seam_never_rewrite_roots_toml() {
    let base = scratch();
    let layout = imported(&base);
    let before = fs::read(base.join(CONFIG_FILE)).unwrap();
    assert_eq!(Roots::open(&base, None, None).remember(), Ok(false));
    let seam = DrillRoots {
        content: layout.content.clone(),
        assets: None,
        userdata: None,
    };
    assert_eq!(Roots::open(&base, Some(seam), None).remember(), Ok(false));
    assert_eq!(fs::read(base.join(CONFIG_FILE)).unwrap(), before);
}

#[test]
fn replacing_roots_toml_finishes_an_interrupted_replace() {
    let base = scratch();
    let exe = program(&base, "program");
    let library = imported(&program(&base, "drive")).library;
    linked_to(&exe, &library, &base.join("elsewhere/library"));
    // An earlier replace that stopped before its rename.
    fs::write(exe.join("roots.toml.new"), b"half").unwrap();
    setup::stage(&exe, &library, Publish::Replace).unwrap();
    assert_eq!(disk::read_config(&exe).unwrap().last_path, Some(library));
    assert!(!exe.join("roots.toml.new").exists());
}

/// A `roots.toml` held open without sharing can't be renamed over; the
/// replace then fails and the old file is exactly as it was.
#[cfg(windows)]
#[test]
fn a_replace_that_cannot_finish_leaves_the_old_file() {
    use std::os::windows::fs::OpenOptionsExt;
    let base = scratch();
    let exe = program(&base, "program");
    let library = imported(&program(&base, "drive")).library;
    linked_to(&exe, &library, &base.join("elsewhere/library"));
    let before = fs::read(exe.join(CONFIG_FILE)).unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(exe.join(CONFIG_FILE))
        .unwrap();
    assert!(setup::stage(&exe, &library, Publish::Replace).is_err());
    drop(held);
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), before);
    assert!(!exe.join("roots.toml.new").exists());
}

#[test]
fn locate_names_this_library_or_another_and_writes_nothing() {
    let base = scratch();
    let exe = program(&base, "program");
    let ours = imported(&program(&base, "drive-b")).library;
    linked_to(&exe, &ours, &base.join("drive-a/library"));
    let theirs = imported(&program(&base, "drive-c")).library;
    let plain = program(&base, "plain");
    let config = fs::read(exe.join(CONFIG_FILE)).unwrap();
    let (ours_before, theirs_before) = (snapshot(&ours), snapshot(&theirs));
    assert_eq!(locate(&exe, &ours), Ok(Located::Same(ours.clone())));
    assert_eq!(
        locate(&exe, &theirs),
        Ok(Located::Other {
            library: theirs.clone(),
            label: "My library".into()
        })
    );
    assert!(locate(&exe, &plain)
        .unwrap_err()
        .contains("isn't a DevPULSE library"));
    assert!(locate(&exe, Path::new("relative")).is_err());
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), config);
    assert_eq!(snapshot(&ours), ours_before);
    assert_eq!(snapshot(&theirs), theirs_before);
    assert_eq!(fs::read_dir(&plain).unwrap().count(), 0);
}

#[test]
fn another_library_replaces_roots_toml_only_when_asked() {
    let base = scratch();
    let exe = program(&base, "program");
    let drive = imported(&program(&base, "drive")).library;
    linked_to(&exe, &drive, &base.join("unplugged/library"));
    let here = exe.join("library");
    assert!(
        setup::setup_publishing(&exe, &here, Mode::Imported, "Here", Publish::New)
            .unwrap_err()
            .contains("already exists")
    );
    assert!(!here.exists());
    let layout =
        setup::setup_publishing(&exe, &here, Mode::Imported, "Here", Publish::Replace).unwrap();
    let config = disk::read_config(&exe).unwrap();
    assert_eq!(
        (config.mode, config.label.as_str()),
        (Mode::Imported, "Here")
    );
    assert_eq!(Roots::open(&exe, None, None).layout().unwrap(), layout);
    assert!(
        read_marker(&drive).is_ok(),
        "the drive's library is untouched"
    );
}

/// The tests that touch the process-wide handle take turns.
static GLOBAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A probe that connects is installed; one that raced a `roots.toml` write
/// is not.
#[test]
fn a_reconnect_installs_only_a_probe_no_choice_has_overtaken() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let base = scratch();
    let exe = program(&base, "program");
    let drive = imported(&program(&base, "drive")).library;
    linked_to(&exe, &drive, &drive);
    let away = base.join("away");
    fs::rename(&drive, &away).unwrap();
    *global().write().unwrap() = Some(Roots::open(&exe, None, None));
    assert!(!needs_setup() && try_layout().is_err(), "unplugged");
    // Plugged back in, but the screen wrote roots.toml while it probed.
    fs::rename(&away, &drive).unwrap();
    let raced = reconnect_with(|| {
        disk::CONFIG_WRITES.fetch_add(1, Ordering::AcqRel);
        Roots::open(&exe, None, None)
    });
    assert_eq!(raced, None);
    assert!(try_layout().is_err(), "the raced probe was not installed");
    // Tests running alongside write configurations of their own, which the
    // guard counts too; a quiet moment comes within a few tries.
    let layout = (0..100)
        .find_map(|_| reconnect_with(|| Roots::open(&exe, None, None)))
        .unwrap();
    assert_eq!(layout.library, drive);
    assert_eq!(try_layout().unwrap(), layout);
    *global().write().unwrap() = None;
}

/// ST2b: pulled out mid-session, writes are refused and readers keep their
/// folders; another drive in its place is never written to; back on a new
/// letter, a path cached before lands in the library there.
#[test]
fn an_unplugged_library_refuses_writes_and_comes_back_on_a_new_letter() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let base = scratch();
    let exe = program(&base, "program");
    let first = imported(&program(&base, "drive-a")).library;
    linked_to(&exe, &first, &first);
    *global().write().unwrap() = None;
    let before = generation();
    (0..100)
        .find_map(|_| reconnect_with(|| Roots::open(&exe, None, None)))
        .unwrap();
    assert!(generation() > before);
    let note = first.join("accounts/me/content/note.json");
    let outside = base.join("elsewhere.txt");
    assert_eq!(writable(&note), Ok(note.clone()));
    assert_eq!(writable(&outside), Ok(outside.clone()));

    // Pulled out: a failed read notices it.
    let parked = base.join("parked");
    fs::rename(&first, &parked).unwrap();
    io_failed(&note);
    assert!(is_unplugged());
    assert!(writable(&note).unwrap_err().contains("was unplugged"));
    assert_eq!(content_root(), first.join("accounts/me/content"));
    assert_eq!(writable(&outside), Ok(outside.clone()));

    // Another library takes its place: still refused, nothing opens there.
    let stranger = imported(&program(&base, "stranger")).library;
    fs::rename(&stranger, &first).unwrap();
    assert_eq!(reconnect_with(|| Roots::open(&exe, None, None)), None);
    assert!(writable(&note).is_err());
    fs::rename(&first, &stranger).unwrap();

    // Back on another letter.
    let second = program(&base, "drive-b").join("library");
    fs::rename(&parked, &second).unwrap();
    let back = (0..100)
        .find_map(|_| {
            reconnect_with(|| {
                let mut roots = Roots::open(&exe, None, None);
                let _ = roots.refresh_with_candidates(std::slice::from_ref(&second));
                roots
            })
        })
        .unwrap();
    assert_eq!(back.library, second);
    assert!(!is_unplugged());
    assert_eq!(
        writable(&note),
        Ok(second.join("accounts/me/content/note.json")),
        "a path cached before lands in the library on its new letter"
    );
    assert_eq!(library(), Some(second.clone()));
    assert_eq!(disk::read_config(&exe).unwrap().last_path, Some(second));
    *global().write().unwrap() = None;
}

/// ST5: a folder joins the library in place. Nothing inside it is written;
/// its files resolve by reference, go offline when it is away, and come back
/// on another "drive" by the files it is known by — even with one added.
#[test]
fn a_location_joins_in_place_and_follows_its_files() {
    // Saving a location asks the process-wide handle (ST2b's guard), so
    // these take turns with the tests that install one.
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "drive/videos");
    fs::write(videos.join("intro.mp4"), vec![1u8; 300]).unwrap();
    fs::create_dir_all(videos.join("talks")).unwrap();
    fs::write(videos.join("talks/one.mp4"), vec![2u8; 500]).unwrap();
    let before = snapshot(&videos);

    let location = store.add(&videos, "").unwrap();
    assert_eq!(location.label, "videos");
    assert!(
        location.path.is_relative(),
        "on the library's own drive it travels with it"
    );
    assert_eq!(location.sample.len(), 2);
    assert_eq!(snapshot(&videos), before, "nothing is written inside");
    assert!(store.add(&videos, "again").unwrap_err().contains("already"));
    assert!(store
        .add(&layout.content, "mine")
        .unwrap_err()
        .contains("inside your library"));
    assert!(store
        .add(&base, "all")
        .unwrap_err()
        .contains("library is inside"));

    let reference = location_reference(&location, Path::new("talks/one.mp4"));
    assert_eq!(
        reference,
        format!("locations/{}/talks/one.mp4", location.id)
    );
    assert_eq!(
        store.resolve(Path::new(&reference)),
        Some(videos.join("talks/one.mp4"))
    );
    let climbing = format!("locations/{}/../secret.txt", location.id);
    assert_eq!(store.resolve(Path::new(&climbing)), None);

    // Unplugged: offline, never resolved, still named.
    let away = base.join("away");
    fs::rename(base.join("drive"), &away).unwrap();
    assert_eq!(store.list().unwrap()[0].at, None);
    assert_eq!(store.resolve(Path::new(&reference)), None);
    assert_eq!(store.of(Path::new(&reference)).unwrap().label, "videos");

    // Back elsewhere, with a file added since.
    fs::write(away.join("videos/new.mp4"), b"new").unwrap();
    assert_eq!(
        store.refresh_with(|_| vec![away.join("videos")], |_| None),
        Ok(1)
    );
    assert_eq!(
        store.resolve(Path::new(&reference)),
        Some(away.join("videos/talks/one.mp4"))
    );
    assert_eq!(store.list().unwrap()[0].at, Some(away.join("videos")));
}

/// ST5: a folder that doesn't hold a location's files is never taken for
/// it without the person saying so, and Remove forgets only the record.
#[test]
fn a_different_folder_is_never_taken_for_a_location_without_asking() {
    // Saving a location asks the process-wide handle (ST2b's guard), so
    // these take turns with the tests that install one.
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "videos");
    for name in ["a.mp4", "b.mp4", "c.mp4"] {
        fs::write(videos.join(name), name.as_bytes()).unwrap();
    }
    let id = store.add(&videos, "Videos drive").unwrap().id;
    let other = program(&base, "other");
    fs::write(other.join("holiday.mp4"), b"someone else's").unwrap();
    let other_before = snapshot(&other);
    fs::rename(&videos, base.join("gone")).unwrap();

    assert_eq!(store.refresh_with(|_| vec![other.clone()], |_| None), Ok(0));
    assert_eq!(store.locate(&id, &other, false), Ok(false));
    assert_eq!(store.list().unwrap()[0].at, None, "nothing changed yet");
    assert_eq!(store.locate(&id, &other, true), Ok(true));
    assert_eq!(store.list().unwrap()[0].at, Some(other.clone()));

    store.remove(&id).unwrap();
    assert!(store.list().unwrap().is_empty());
    assert_eq!(snapshot(&other), other_before, "files are never touched");
    assert!(store.remove(&id).is_err());
}

/// ST5a′: lists and painters read the last look, so no frame waits on a
/// drive. A location seen gone resolves to nothing without its drive being
/// asked; seen back, or turned up somewhere new, it resolves again, and
/// each look that saw a change is counted.
#[test]
fn a_location_is_seen_going_coming_back_and_moving() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "drive/videos");
    fs::write(videos.join("intro.mp4"), vec![1u8; 300]).unwrap();
    let location = store.add(&videos, "").unwrap();
    let reference = location_reference(&location, Path::new("intro.mp4"));
    assert_eq!(store.placed().unwrap()[0].at, Some(videos.clone()));
    let start = locations::changes();
    store.list().unwrap();
    assert_eq!(
        locations::changes(),
        start,
        "nothing moved, nothing counted"
    );

    // Pulled: the last look stands until something looks again.
    fs::rename(base.join("drive"), base.join("away")).unwrap();
    assert_eq!(store.placed().unwrap()[0].at, Some(videos.clone()));
    store.list().unwrap();
    assert!(locations::changes() > start);
    assert_eq!(store.placed().unwrap()[0].at, None);

    // Back: an offline location isn't asked until a look sees it.
    fs::rename(base.join("away"), base.join("drive")).unwrap();
    assert_eq!(store.resolve(Path::new(&reference)), None);
    let gone = locations::changes();
    store.list().unwrap();
    assert!(locations::changes() > gone);
    assert_eq!(
        store.resolve(Path::new(&reference)),
        Some(videos.join("intro.mp4"))
    );

    // Moved while away: found somewhere new by its files.
    let other = base.join("other-drive");
    fs::rename(base.join("drive"), &other).unwrap();
    store.list().unwrap();
    assert_eq!(
        store.refresh_with(|_| vec![other.join("videos")], |_| None),
        Ok(1)
    );
    assert_eq!(store.placed().unwrap()[0].at, Some(other.join("videos")));
    assert_eq!(
        store.resolve(Path::new(&reference)),
        Some(other.join("videos/intro.mp4"))
    );
}

/// The same folder, however each side spells it (short names, case).
fn same_folder(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

/// ST5c: a location found by its identity comes back where its folder went,
/// and a folder in the Recycle Bin is never taken, though it keeps its
/// identity there. The record names an identity whatever this machine keeps
/// (a container on ZFS keeps none: the forge's Linux runner), and the finder
/// stands in for the OS.
#[test]
fn a_location_comes_back_by_its_identity_but_never_from_the_bin() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let videos = program(&base, "drive/videos");
    fs::write(videos.join("intro.mp4"), vec![1u8; 300]).unwrap();
    let record = serde_json::json!({
        "v": 1,
        "locations": [{
            "id": "loc-known",
            "label": "videos",
            "path": videos,
            "identity": { "volume": "test-volume", "file": "test-folder" },
            "sample": [["intro.mp4", 300]]
        }]
    });
    fs::write(
        layout.userdata.join("locations.json"),
        serde_json::to_string_pretty(&record).unwrap(),
    )
    .unwrap();
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    assert!(store.load().unwrap()[0].identity.is_some());

    let bin = program(&base, "drive/$Recycle.Bin/S-1/$R0ABC");
    fs::rename(&videos, &bin).unwrap();
    assert_eq!(
        store.refresh_with(|_| Vec::new(), |_| Some(bin.clone())),
        Ok(0)
    );
    assert_eq!(store.list().unwrap()[0].at, None);

    let moved = program(&base, "drive/archive/videos-renamed");
    fs::remove_dir(&moved).unwrap();
    fs::rename(&bin, &moved).unwrap();
    assert_eq!(
        store.refresh_with(|_| Vec::new(), |_| Some(moved.clone())),
        Ok(1)
    );
    assert_eq!(store.list().unwrap()[0].at, Some(moved.clone()));
}

/// ST5c, Windows: an NTFS folder's real identity is taken when it is added,
/// and the folder is opened by it wherever it went on its drive.
#[cfg(windows)]
#[test]
fn windows_opens_a_moved_location_by_its_real_identity() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "drive/videos");
    fs::write(videos.join("intro.mp4"), vec![1u8; 300]).unwrap();
    let location = store.add(&videos, "").unwrap();
    assert!(location.identity.is_some(), "an NTFS folder has one");
    assert_eq!(
        location
            .identity
            .as_ref()
            .map(locations::Identity::folder_id),
        dpl_volume::identify(&videos)
    );
    let again = program(&base, "drive/elsewhere/deeper");
    let again = again.join("videos-again");
    fs::rename(&videos, &again).unwrap();
    assert_eq!(
        store.refresh_with(
            |_| Vec::new(),
            |identity| dpl_volume::find(&identity.folder_id())
        ),
        Ok(1)
    );
    let at = store.list().unwrap()[0].at.clone().unwrap();
    assert!(same_folder(&at, &again));
}

/// ST5c: a location renamed and moved on its drive while away is found by
/// the search near where it was, by its files; the refresh before the first
/// paint never searches.
#[test]
fn a_location_moved_on_its_drive_is_found_by_the_search() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "drive/packs/videos");
    fs::write(videos.join("intro.mp4"), vec![1u8; 300]).unwrap();
    fs::write(videos.join("outro.mp4"), vec![2u8; 200]).unwrap();
    store.add(&videos, "").unwrap();
    // A copy in the bin, and the real folder moved and renamed.
    let bin = program(&base, "drive/$Recycle.Bin/videos");
    fs::write(bin.join("intro.mp4"), vec![1u8; 300]).unwrap();
    fs::write(bin.join("outro.mp4"), vec![2u8; 200]).unwrap();
    let moved = program(&base, "drive/archive/2026");
    let moved = moved.join("videos-old");
    fs::rename(&videos, &moved).unwrap();

    assert_eq!(store.refresh_with(|_| Vec::new(), |_| None), Ok(0));
    assert_eq!(store.list().unwrap()[0].at, None, "not searched yet");
    assert_eq!(store.search(1_000), Ok(1));
    let at = store.list().unwrap()[0].at.clone().unwrap();
    assert!(same_folder(&at, &moved));
}

/// ST5c: Change folder… points a location anywhere the person says, but
/// never at another location's folder or into the library, and the new
/// folder's identity is kept.
#[test]
fn change_folder_takes_a_new_folder_but_not_another_location() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let videos = program(&base, "videos");
    fs::write(videos.join("a.mp4"), b"a").unwrap();
    let audio = program(&base, "audio");
    fs::write(audio.join("a.wav"), b"a").unwrap();
    let id = store.add(&videos, "").unwrap().id;
    store.add(&audio, "").unwrap();

    assert_eq!(
        store.locate(&id, &audio, true),
        Err("That folder is already the location 'audio'.".into())
    );
    assert!(store
        .locate(&id, &layout.content, true)
        .unwrap_err()
        .contains("inside your library"));

    let new = program(&base, "new-drive/videos");
    fs::write(new.join("b.mp4"), b"b").unwrap();
    assert_eq!(store.locate(&id, &new, false), Ok(false), "asks first");
    assert_eq!(store.locate(&id, &new, true), Ok(true));
    let placed = store.list().unwrap();
    let changed = placed.iter().find(|p| p.location.id == id).unwrap();
    assert_eq!(changed.at, Some(new.clone()));
    assert_eq!(
        changed
            .location
            .identity
            .as_ref()
            .map(locations::Identity::folder_id),
        dpl_volume::identify(&new)
    );
}

/// ST5c: a record written before identities learns its folder's the first
/// time the folder is seen.
#[test]
fn an_older_record_learns_its_identity_when_its_folder_is_seen() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let videos = program(&base, "videos");
    fs::write(videos.join("a.mp4"), b"a").unwrap();
    let record = serde_json::json!({
        "v": 1,
        "locations": [{
            "id": "loc-older",
            "label": "videos",
            "path": videos,
            "sample": [["a.mp4", 1]]
        }]
    });
    fs::write(
        layout.userdata.join("locations.json"),
        serde_json::to_string_pretty(&record).unwrap(),
    )
    .unwrap();
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    assert_eq!(store.load().unwrap()[0].identity, None);
    assert_eq!(store.refresh_with(|_| Vec::new(), |_| None), Ok(0));
    assert_eq!(
        store.load().unwrap()[0]
            .identity
            .as_ref()
            .map(locations::Identity::folder_id),
        dpl_volume::identify(&videos)
    );
}

/// ST5a′: where drives appear outside Windows. Linux's mount table (any
/// architecture) names them exactly, escapes and all. A drive that's away
/// has no entry, so its root is guessed from the path's shape: usbmount's
/// `/media/usb0` one folder down, udisks's `/media/<user>/<label>` two, and
/// macOS's `/Volumes/<name>` and `/mnt/<name>` one.
#[test]
fn drives_are_found_where_each_os_mounts_them() {
    let table = "/dev/sda2 / ext4 rw,relatime 0 0\n\
                 proc /proc proc rw 0 0\n\
                 /dev/sdb1 /media/pi/MY\\040STICK vfat rw 0 0\n\
                 /dev/sdc1 /media/usb0 vfat rw 0 0\n\
                 /dev/sdd1 /run/media/ana/Footage exfat rw 0 0\n\
                 drvfs /mnt/c 9p rw 0 0\n\
                 tmpfs /mnt tmpfs rw 0 0\n";
    let mounts = discovery::mounts_in(table);
    let named: Vec<PathBuf> = [
        "/media/pi/MY STICK",
        "/media/usb0",
        "/run/media/ana/Footage",
        "/mnt/c",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(mounts, named);

    let root = |path: &str| discovery::root_among(Path::new(path), &mounts);
    assert_eq!(
        root("/media/pi/MY STICK/videos"),
        Some(PathBuf::from("/media/pi/MY STICK"))
    );
    assert_eq!(
        root("/media/usb0/clips/a"),
        Some(PathBuf::from("/media/usb0"))
    );
    assert_eq!(root("/home/pi/videos"), None);

    let shapes = |path: &str| discovery::shape_roots(Path::new(path));
    assert_eq!(
        shapes("/media/pi/STICK/videos"),
        vec![PathBuf::from("/media/pi"), PathBuf::from("/media/pi/STICK")]
    );
    assert_eq!(
        shapes("/Volumes/Footage/clips"),
        vec![PathBuf::from("/Volumes/Footage")]
    );
    assert_eq!(shapes("/mnt/d/videos"), vec![PathBuf::from("/mnt/d")]);
    assert!(shapes("/home/u/videos").is_empty());

    // usbmount's stick came back as usb1; udisks's as a new label.
    let now = [
        PathBuf::from("/media/usb1"),
        PathBuf::from("/media/pi/STICK1"),
    ];
    let again = |last: &str| -> Vec<PathBuf> {
        let last = Path::new(last);
        discovery::shape_roots(last)
            .iter()
            .flat_map(|old| candidates_on_roots(last, old, &now))
            .collect()
    };
    assert!(again("/media/usb0/clips").contains(&PathBuf::from("/media/usb1/clips")));
    assert!(again("/media/pi/STICK/videos").contains(&PathBuf::from("/media/pi/STICK1/videos")));
}

/// ST5b: the pinned packs and Browse's libraries join Locations once, drive
/// or no drive. Every folder waits to be indexed; one already a location,
/// or the library's own, never joins twice; each list is kept, never
/// deleted; and one that joined while away notes its files once it's back.
#[test]
fn the_old_lists_move_into_locations_once() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *global().write().unwrap() = None;
    let base = scratch();
    let layout = imported(&program(&base, "program"));
    let store = locations::Store {
        library: &layout.library,
        userdata: &layout.userdata,
    };
    let video = program(&base, "packs/video");
    fs::write(video.join("intro.mp4"), vec![1u8; 300]).unwrap();
    let away = base.join("unplugged/audio");
    let shelf = program(&base, "presets");
    fs::write(shelf.join("look.png"), b"png").unwrap();
    fs::create_dir_all(layout.content.join("elements")).unwrap();
    let pinned = serde_json::to_string(&[&video, &away, &video]).unwrap();
    fs::write(layout.content.join("elements/sources.json"), &pinned).unwrap();
    let libraries = serde_json::to_string(&[&shelf, &layout.content]).unwrap();
    fs::write(layout.userdata.join("libraries.json"), &libraries).unwrap();

    let (joined, notes) = store.adopt_old_lists(&layout.content).unwrap();
    assert_eq!(joined, 3, "{notes:?}");
    assert_eq!(notes.len(), 1, "the library's own folder never joins");
    let placed = store.list().unwrap();
    assert!(placed.iter().all(|p| p.location.waiting));
    let audio = placed.iter().find(|p| p.location.label == "audio").unwrap();
    assert_eq!(audio.at, None, "offline, and still listed");
    assert!(audio.location.sample.is_empty());
    let kept = layout.userdata.join("moved-to-locations");
    assert_eq!(
        fs::read_to_string(kept.join("sources.json")).unwrap(),
        pinned
    );
    assert_eq!(
        fs::read_to_string(kept.join("libraries.json")).unwrap(),
        libraries
    );
    assert!(!layout.content.join("elements/sources.json").exists());
    assert_eq!(
        store.adopt_old_lists(&layout.content).unwrap(),
        (0, Vec::new())
    );

    // Its drive is back: indexed, it stops waiting and notes its files.
    fs::create_dir_all(&away).unwrap();
    fs::write(away.join("hit.wav"), b"wav").unwrap();
    store.list().unwrap();
    let id = audio.location.id.clone();
    store.indexed(&id).unwrap();
    let audio = store
        .placed()
        .unwrap()
        .into_iter()
        .find(|p| p.location.id == id)
        .unwrap();
    assert!(!audio.location.waiting);
    assert_eq!(audio.location.sample, vec![("hit.wav".to_string(), 3)]);

    // A file inside a location is found there; one outside isn't.
    let (holder, inside) = store.containing(&video.join("intro.mp4")).unwrap();
    assert_eq!(
        (holder.label.as_str(), inside),
        ("video", PathBuf::from("intro.mp4"))
    );
    assert!(store.containing(&base.join("elsewhere.mp4")).is_none());
}

/// A library with the program holding a little of everything: a card, the
/// index, a cached poster, a temp file (never moved) and a location beside
/// the program, recorded relative to the library as `Store::stored` does.
fn switchable(base: &Path) -> (PathBuf, Layout, PathBuf) {
    let exe = program(base, "program");
    let layout = imported(&exe);
    fs::create_dir_all(layout.content.join("library/slides")).unwrap();
    fs::write(layout.content.join("library/slides/one.json"), b"{\"v\":3}").unwrap();
    fs::write(layout.userdata.join("index.db"), vec![9u8; 150_000]).unwrap();
    fs::create_dir_all(layout.cache.join("locations/loc-near")).unwrap();
    fs::write(layout.cache.join("locations/loc-near/a.jpg"), b"jpg").unwrap();
    fs::write(layout.temp.join("half-render.tmp"), b"temp").unwrap();
    let near = program(base, "near");
    // `program/library` → `near`, as `Store::stored` records a same-drive folder.
    let record = serde_json::json!({
        "v": 1,
        "locations": [{ "id": "loc-near", "label": "near", "path": "../../near", "sample": [] }]
    });
    fs::write(
        layout.userdata.join("locations.json"),
        serde_json::to_string_pretty(&record).unwrap(),
    )
    .unwrap();
    (exe, layout, near)
}

/// Where the record in `userdata` says the one location is, in full.
fn location_in(library: &Path, userdata: &Path) -> PathBuf {
    let raw = fs::read_to_string(userdata.join("locations.json")).unwrap();
    let record: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let path = PathBuf::from(record["locations"][0]["path"].as_str().unwrap());
    disk::absolute(&path, library).unwrap()
}

/// A tree's content without `common/temp` and the marker files.
fn library_snapshot(library: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    snapshot(library)
        .into_iter()
        .filter(|(rel, _)| {
            !rel.starts_with("common/temp")
                && rel != Path::new(MARKER_FILE)
                && rel != Path::new(RETIRED_MARKER)
        })
        .collect()
}

#[test]
fn a_library_switch_plan_counts_everything_but_temp_and_writes_nothing() {
    let base = scratch();
    let (exe, layout, _) = switchable(&base);
    let before = snapshot(&layout.library);
    let config = fs::read(exe.join(CONFIG_FILE)).unwrap();
    let to = base.join("drive/DevPULSE");
    let plan = switch::plan(&exe, &to).unwrap();
    // What the copy copies: the marker is published last, not copied.
    let kept: Vec<_> = before
        .iter()
        .filter(|(rel, _)| !rel.starts_with("common/temp") && rel != Path::new(MARKER_FILE))
        .collect();
    assert_eq!(plan.files, kept.len() as u64);
    assert_eq!(
        plan.bytes,
        kept.iter()
            .map(|(_, bytes)| bytes.len() as u64)
            .sum::<u64>()
    );
    assert_eq!(
        (plan.from, plan.to.clone(), plan.mode, plan.label.as_str()),
        (exe.join("library"), to.clone(), Mode::Linked, "My library")
    );
    assert!(!to.exists());
    assert_eq!(snapshot(&layout.library), before);
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), config);
}

#[test]
fn the_library_moves_exactly_keeps_its_id_and_retires_the_old_copy() {
    let base = scratch();
    let (exe, layout, near) = switchable(&base);
    let before = library_snapshot(&layout.library);
    let id = read_marker(&layout.library).unwrap().id;
    let to = base.join("drive/deeper/DevPULSE");
    let progress = MoveProgress::default();
    let moved = switch::switch(&exe, &to, &progress).unwrap();

    // The copy is exact apart from the rebased locations, and keeps its id.
    let config = disk::read_config(&exe).unwrap();
    assert_eq!(
        (config.mode, config.id.clone(), config.last_path),
        (Mode::Linked, id.clone(), Some(to.clone()))
    );
    assert_eq!(read_marker(&to).unwrap().id, id);
    let without_locations = |tree: Vec<(PathBuf, Vec<u8>)>| -> Vec<_> {
        tree.into_iter()
            .filter(|(rel, _)| !rel.ends_with("locations.json"))
            .collect()
    };
    assert_eq!(
        without_locations(library_snapshot(&to)),
        without_locations(before)
    );
    assert_eq!(fs::read_dir(to.join("common/temp")).unwrap().count(), 0);
    assert_eq!(location_in(&to, &moved.layout.userdata), near);
    assert_eq!(
        progress.checked_files.load(Ordering::Relaxed),
        progress.copied_files.load(Ordering::Relaxed)
    );

    // The old copy is labelled, its marker retired, nothing deleted.
    let old = exe.join("library.moved-to-DevPULSE");
    assert_eq!((moved.old.clone(), moved.note.clone()), (old.clone(), None));
    assert!(!exe.join("library").exists());
    assert!(!old.join(MARKER_FILE).exists());
    assert_eq!(read_marker(&to).unwrap(), {
        let raw = fs::read_to_string(old.join(RETIRED_MARKER)).unwrap();
        serde_json::from_str::<Marker>(&raw).unwrap()
    });
    assert!(old.join("common/temp/half-render.tmp").is_file());
    assert_eq!(
        Roots::open(&exe, None, None).layout().unwrap().library,
        to,
        "the next launch opens the moved library"
    );

    // And back with the program.
    let back = switch::switch(&exe, &exe.join("library"), &MoveProgress::default()).unwrap();
    let config = disk::read_config(&exe).unwrap();
    assert_eq!((config.mode, config.last_path), (Mode::Imported, None));
    assert_eq!(read_marker(&exe.join("library")).unwrap().id, id);
    assert_eq!(
        location_in(&exe.join("library"), &back.layout.userdata),
        near
    );
    assert_eq!(
        back.old,
        base.join("drive/deeper/DevPULSE.moved-to-program")
    );
}

#[test]
fn a_retired_copy_is_never_found_again() {
    let base = scratch();
    let (exe, _, _) = switchable(&base);
    let moved =
        switch::switch(&exe, &base.join("drive/DevPULSE"), &MoveProgress::default()).unwrap();
    assert!(
        locate(&exe, &moved.old).is_err(),
        "Locate… finds no library"
    );
    let other = program(&base, "other");
    assert!(
        setup_at(&other, &moved.old, Mode::Linked, "Again").is_err(),
        "setup never adopts it"
    );
    assert!(!other.join(CONFIG_FILE).exists());
}

#[test]
fn a_switch_refuses_a_busy_nested_or_missing_library() {
    let base = scratch();
    let (exe, layout, _) = switchable(&base);
    let busy = program(&base, "busy");
    fs::write(busy.join("notes.txt"), b"mine").unwrap();
    let refused = |to: &Path| switch::plan(&exe, to).unwrap_err();
    assert!(refused(&busy).contains("already holds files"));
    assert!(refused(&layout.content.join("deep")).contains("inside itself"));
    assert!(refused(&exe).contains("holds your library"));
    assert!(switch::plan(&exe, Path::new("relative")).is_err());
    assert_eq!(fs::read(busy.join("notes.txt")).unwrap(), b"mine");

    let away = program(&base, "away");
    let gone = imported(&program(&base, "unplugged")).library;
    linked_to(&away, &gone, &base.join("nowhere/library"));
    assert!(switch::plan(&away, &base.join("drive/x"))
        .unwrap_err()
        .contains("isn't connected"));
}

/// A file another program holds open without sharing fails the copy; the
/// switch then removes what it made and the library and config are as
/// they were.
#[cfg(windows)]
#[test]
fn a_failed_switch_changes_nothing() {
    use std::os::windows::fs::OpenOptionsExt;
    let base = scratch();
    let (exe, layout, _) = switchable(&base);
    let before = snapshot(&layout.library);
    let config = fs::read(exe.join(CONFIG_FILE)).unwrap();
    let to = base.join("drive/DevPULSE");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(layout.userdata.join("index.db"))
        .unwrap();
    let error = switch::switch(&exe, &to, &MoveProgress::default()).unwrap_err();
    drop(held);
    assert!(error.contains("Nothing was changed"), "{error}");
    assert!(!to.exists());
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), config);
    assert_eq!(snapshot(&layout.library), before);
}

#[test]
fn a_stopped_move_removes_what_it_made_and_changes_nothing() {
    let base = scratch();
    let (exe, layout, _) = switchable(&base);
    let before = snapshot(&layout.library);
    let config = fs::read(exe.join(CONFIG_FILE)).unwrap();
    let to = base.join("drive/DevPULSE");
    let progress = MoveProgress::default();
    progress.stop.store(true, Ordering::Relaxed);
    let error = switch::switch(&exe, &to, &progress).unwrap_err();
    assert!(error.contains("You stopped the move"), "{error}");
    assert!(error.contains("Nothing was changed"), "{error}");
    assert!(!to.exists());
    assert_eq!(fs::read(exe.join(CONFIG_FILE)).unwrap(), config);
    assert_eq!(snapshot(&layout.library), before);
}

#[test]
fn the_progress_knows_its_totals_and_copying_reaches_them() {
    let base = scratch();
    let (exe, _, _) = switchable(&base);
    let progress = MoveProgress::default();
    let card = "accounts/me/content/library/slides/one.json";
    let when = fs::metadata(exe.join("library").join(card))
        .unwrap()
        .modified()
        .unwrap();
    let to = base.join("drive/DevPULSE");
    switch::switch(&exe, &to, &progress).unwrap();
    let total = progress.total_files.load(Ordering::Relaxed);
    assert!(total > 0);
    assert_eq!(progress.copied_files.load(Ordering::Relaxed), total);
    assert_eq!(progress.checked_files.load(Ordering::Relaxed), total);
    let bytes = progress.total_bytes.load(Ordering::Relaxed);
    assert_eq!(progress.copied_bytes.load(Ordering::Relaxed), bytes);
    assert_eq!(progress.checked_bytes.load(Ordering::Relaxed), bytes);
    assert_eq!(
        fs::metadata(to.join(card)).unwrap().modified().unwrap(),
        when,
        "a copy keeps when the file last changed"
    );
}

/// A location on the library's old drive is recorded in full once the library
/// is on another drive, and relative again when it comes back. Only the
/// record is read and written, so the drives needn't exist.
#[test]
fn a_location_is_recorded_in_full_when_the_library_changes_drive() {
    #[cfg(windows)]
    let (old, new, near) = (r"D:\work\DevPULSE", r"E:\DevPULSE", r"D:\work\near");
    #[cfg(not(windows))]
    let (old, new, near) = (
        "/media/me/one/work/DevPULSE",
        "/media/me/two/DevPULSE",
        "/media/me/one/work/near",
    );
    let (old, new, near) = (Path::new(old), Path::new(new), Path::new(near));
    let userdata = scratch();
    let stored = |path: &Path| {
        let record = serde_json::json!({
            "v": 1,
            "locations": [{ "id": "loc-near", "label": "near", "path": path, "sample": [] }]
        });
        fs::write(
            userdata.join("locations.json"),
            serde_json::to_string_pretty(&record).unwrap(),
        )
        .unwrap();
    };
    let recorded = || {
        let raw = fs::read_to_string(userdata.join("locations.json")).unwrap();
        let record: serde_json::Value = serde_json::from_str(&raw).unwrap();
        PathBuf::from(record["locations"][0]["path"].as_str().unwrap())
    };
    stored(Path::new("../near"));
    locations::rebase(&userdata, old, new).unwrap();
    assert_eq!(recorded(), near, "another drive: the whole path");
    locations::rebase(&userdata, new, old).unwrap();
    assert_eq!(recorded(), Path::new("../near"), "back: relative again");
}

#[test]
fn a_requested_move_waits_for_the_next_launch_and_runs_once() {
    let base = scratch();
    let (exe, layout, _) = switchable(&base);
    let busy = program(&base, "busy");
    fs::write(busy.join("notes.txt"), b"mine").unwrap();
    assert!(switch::request(&exe, &busy).is_err());
    assert!(
        !exe.join(MOVE_FILE).exists(),
        "a refused move is never recorded"
    );

    let to = base.join("drive/DevPULSE");
    switch::request(&exe, &to).unwrap();
    assert_eq!(switch::pending(&exe).unwrap(), Some(to.clone()));
    assert!(!to.exists(), "asking moves nothing");
    assert!(layout.library.join(MARKER_FILE).is_file());

    switch::run_pending(&exe, &MoveProgress::default()).unwrap();
    assert_eq!(switch::pending(&exe).unwrap(), None);
    assert_eq!(disk::read_config(&exe).unwrap().last_path, Some(to.clone()));

    // A move that can't run is forgotten, so it never repeats every launch.
    switch::request(&exe, &base.join("drive/again")).unwrap();
    fs::create_dir_all(base.join("drive/again")).unwrap();
    fs::write(base.join("drive/again/mine.txt"), b"mine").unwrap();
    assert!(switch::run_pending(&exe, &MoveProgress::default())
        .unwrap_err()
        .contains("already holds files"));
    assert_eq!(switch::pending(&exe).unwrap(), None);
    assert_eq!(disk::read_config(&exe).unwrap().last_path, Some(to));
}

#[test]
fn the_r303_home_is_carried_into_userdata_ai_and_left_untouched() {
    let root = scratch();
    let layout = imported(&root);
    let r303 = crate::ai_carry::r303_home(&layout);
    fs::create_dir_all(r303.join("chat/library/roles")).unwrap();
    fs::create_dir_all(r303.join("projects/p1/chats")).unwrap();
    fs::write(r303.join("chat/accounts.db"), b"accounts").unwrap();
    fs::write(r303.join("chat/library/roles/mine.json"), b"{}").unwrap();
    fs::write(r303.join("projects/p1/chats/one.jsonl"), b"{}\n").unwrap();
    // An older home holds the same name: the newer home wins.
    fs::create_dir_all(layout.userdata.join("chat")).unwrap();
    fs::write(layout.userdata.join("chat/accounts.db"), b"older").unwrap();
    let before = snapshot(&r303);

    let mut roots = Roots::open(&root, None, None);
    roots.ensure_rings().unwrap();
    assert_eq!(layout.ai, layout.userdata.join(".ai"));
    assert_eq!(
        fs::read(layout.ai.join("chat/accounts.db")).unwrap(),
        b"accounts"
    );
    assert_eq!(
        fs::read(layout.ai.join("chat/library/roles/mine.json")).unwrap(),
        b"{}"
    );
    assert_eq!(
        fs::read(layout.ai.join("projects/p1/chats/one.jsonl")).unwrap(),
        b"{}\n"
    );
    assert_eq!(snapshot(&r303), before, "the source is only read");
    assert!(!layout.ai.join("chat.carrying").exists());
    assert!(!layout.ai.join("projects.carrying").exists());

    // Once carried, `.userdata/.ai` is the truth: a later open never copies
    // over it.
    fs::write(layout.ai.join("chat/accounts.db"), b"newer").unwrap();
    fs::write(r303.join("chat/accounts.db"), b"stale").unwrap();
    roots.ensure_rings().unwrap();
    assert_eq!(
        fs::read(layout.ai.join("chat/accounts.db")).unwrap(),
        b"newer"
    );
}

#[test]
fn ai_data_from_before_r303_is_carried_when_no_newer_home_has_it() {
    let root = scratch();
    let layout = imported(&root);
    let old = layout.userdata.join("chat");
    fs::create_dir_all(old.join("library/rooms")).unwrap();
    fs::write(old.join("accounts.db"), b"accounts").unwrap();
    fs::write(old.join("library/rooms/mine.json"), b"{}").unwrap();
    let before = snapshot(&old);

    let mut roots = Roots::open(&root, None, None);
    roots.ensure_rings().unwrap();
    let new = layout.ai.join("chat");
    assert_eq!(fs::read(new.join("accounts.db")).unwrap(), b"accounts");
    assert_eq!(
        fs::read(new.join("library/rooms/mine.json")).unwrap(),
        b"{}"
    );
    assert_eq!(snapshot(&old), before, "the source is only read");
}

#[test]
fn a_library_without_old_ai_data_just_gets_the_folder() {
    let root = scratch();
    let layout = imported(&root);
    // The reserved folder an older build made: empty, so it goes.
    let reserved = layout.userdata.parent().unwrap().join(".aidata");
    fs::create_dir_all(&reserved).unwrap();
    let mut roots = Roots::open(&root, None, None);
    roots.ensure_rings().unwrap();
    assert!(layout.ai.is_dir());
    assert!(!layout.ai.join("chat").exists());
    assert!(!reserved.exists());
}

/// M8: this computer's list of libraries, in a scratch state folder.
fn machine_list(base: &Path) -> PathBuf {
    base.join("state").join(registry::FILE)
}

#[test]
fn this_computers_last_library_opens_where_no_roots_toml_says_otherwise() {
    let base = scratch();
    let list = machine_list(&base);
    let first = program(&base, "first");
    let layout = imported(&first);
    let opened = Roots::open(&first, None, Some(&list));
    assert_eq!(opened.layout().unwrap(), layout);
    assert_eq!(opened.record(), Ok(true), "the first open goes on the list");
    assert_eq!(
        opened.record(),
        Ok(false),
        "an unchanged list is not rewritten"
    );

    // Another program folder with no roots.toml opens it, as linked.
    let elsewhere = program(&base, "elsewhere");
    let mut listed = Roots::open(&elsewhere, None, Some(&list));
    assert_eq!(listed.layout().unwrap(), layout);
    assert!(listed.listed);
    assert_eq!(listed.config().unwrap().mode, Mode::Linked);
    assert_eq!(listed.remember(), Ok(false));
    assert_eq!(
        fs::read_dir(&elsewhere).unwrap().count(),
        0,
        "no roots.toml"
    );

    // Without a list it asks, as before.
    assert_eq!(
        Roots::open(&elsewhere, None, None).state(),
        &State::Unconfigured
    );

    // A program folder's own roots.toml wins over the list.
    let own = program(&base, "own");
    let own_layout = imported(&own);
    assert_eq!(
        Roots::open(&own, None, Some(&list)).layout().unwrap(),
        own_layout
    );
}

#[test]
fn a_seam_never_reads_or_writes_this_computers_list() {
    let base = scratch();
    let list = machine_list(&base);
    let first = program(&base, "first");
    let layout = imported(&first);
    Roots::open(&first, None, Some(&list)).record().unwrap();
    let before = fs::read(&list).unwrap();
    let scratch_library = imported(&program(&base, "scratch"));
    let seam = DrillRoots {
        content: scratch_library.content.clone(),
        assets: None,
        userdata: None,
    };
    let elsewhere = program(&base, "elsewhere");
    let drilled = Roots::open(&elsewhere, Some(seam), Some(&list));
    assert_eq!(drilled.layout().unwrap().content, scratch_library.content);
    assert_eq!(drilled.record(), Ok(false));
    assert_eq!(fs::read(&list).unwrap(), before);
    assert_ne!(drilled.layout().unwrap().library, layout.library);
}

#[test]
fn a_listed_library_that_is_gone_is_named_and_found_again() {
    let base = scratch();
    let list = machine_list(&base);
    let first = program(&base, "first");
    let layout = imported(&first);
    Roots::open(&first, None, Some(&list)).record().unwrap();
    let away = base.join("away");
    fs::rename(&layout.library, &away).unwrap();
    let elsewhere = program(&base, "elsewhere");
    let mut roots = Roots::open(&elsewhere, None, Some(&list));
    match roots.state() {
        State::Disconnected { reason } => assert!(reason.contains("My library"), "{reason}"),
        other => panic!("expected disconnected, got {other:?}"),
    }
    fs::rename(&away, &layout.library).unwrap();
    assert_eq!(roots.refresh().unwrap(), layout);
}

#[test]
fn an_unreadable_list_is_said_never_skipped() {
    let base = scratch();
    let list = machine_list(&base);
    fs::create_dir_all(list.parent().unwrap()).unwrap();
    fs::write(&list, b"{not json").unwrap();
    let elsewhere = program(&base, "elsewhere");
    match Roots::open(&elsewhere, None, Some(&list)).state() {
        State::Disconnected { reason } => {
            assert!(reason.contains("list of libraries"), "{reason}")
        }
        other => panic!("expected disconnected, got {other:?}"),
    }
    assert_eq!(fs::read(&list).unwrap(), b"{not json", "never overwritten");
}

/// Locate… in a program folder that opened its library from the list points
/// the list, never by making a roots.toml; and such a copy never moves it.
#[test]
fn locate_without_roots_toml_points_this_computers_list() {
    let _turn = GLOBAL
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let base = scratch();
    let list = machine_list(&base);
    let first = program(&base, "first");
    let ours = imported(&first);
    Roots::open(&first, None, Some(&list)).record().unwrap();
    let elsewhere = program(&base, "elsewhere");
    *global().write().unwrap() = Some(Roots::open(&elsewhere, None, Some(&list)));
    assert_eq!(
        locate(&elsewhere, &ours.library),
        Ok(Located::Same(ours.library.clone()))
    );
    assert!(plan_switch(&base.join("moved"))
        .unwrap_err()
        .contains("this computer's list"));

    let theirs = imported(&program(&base, "theirs"));
    link_to(&elsewhere, &theirs.library).unwrap();
    assert_eq!(
        fs::read_dir(&elsewhere).unwrap().count(),
        0,
        "no roots.toml"
    );
    assert_eq!(
        Roots::open(&elsewhere, None, Some(&list)).layout().unwrap(),
        theirs
    );
    *global().write().unwrap() = None;
}

#[test]
fn bringing_in_re_points_locations_to_the_same_folders() {
    let base = scratch();
    let source = legacy(&base, "source");
    let near = program(&base, "near");
    let record = serde_json::json!({
        "v": 1,
        "locations": [{ "id": "loc-near", "label": "near", "path": "../near", "sample": [] }]
    });
    fs::write(
        source.join(".userdata/locations.json"),
        serde_json::to_string_pretty(&record).unwrap(),
    )
    .unwrap();
    let before = snapshot(&source);
    let library = base.join("deeper/library");
    let layout = migrate::move_in(
        &program(&base, "program"),
        &source,
        &library,
        "My library",
        &MoveProgress::default(),
        Publish::New,
    )
    .unwrap();
    let raw = fs::read_to_string(layout.userdata.join("locations.json")).unwrap();
    let moved: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let path = PathBuf::from(moved["locations"][0]["path"].as_str().unwrap());
    assert_eq!(disk::absolute(&path, &library).unwrap(), near);
    assert_eq!(snapshot(&source), before, "the source is only read");
}

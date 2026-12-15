use super::*;

fn editor() -> Editor {
    Editor::new("explainer", wf::find("explainer").unwrap().intake.unwrap())
}

struct Scratch(PathBuf);

/// Each test's own run name. Tests run in parallel in one process, and each
/// removes its run when it ends. With one shared name, `reserve_run` could
/// see a folder another test had just created and then removed, and fail
/// ("File exists", Linux lane on #368).
static NEXT_RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl Scratch {
    fn new() -> Self {
        let dir = std::env::temp_dir().join("dpl-composer-intake-tests");
        let run = NEXT_RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self(reserve_run(&dir, &format!("test-{}-{run}", std::process::id())).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_blank_draft_requires_a_subject_audience_tone_and_narrated_beat() {
    let mut form = editor();
    let errors = form.documents().unwrap_err();
    for field in [
        "subject",
        "audience",
        "tone",
        "beats.beat-1.title",
        "beats.beat-1.narration",
    ] {
        assert!(errors.contains(field), "{errors}");
    }
    form.bible.subject = "Test a branch".into();
    form.bible.audience = "Developers".into();
    form.bible.tone = "Direct".into();
    form.bible.beats[0].title = "Watch the branch".into();
    form.bible.beats[0].narration = "Only lesson moves.".into();
    let (bible, doc) = form.documents().unwrap();
    assert_eq!(bible.id, "test-a-branch");
    assert_eq!(doc.id, "explainer-test-a-branch");
}

#[test]
fn a_promoted_board_keeps_each_title_in_order_and_preserves_unsaved_work() {
    let scratch = Scratch::new();
    wf::save_intake_prefill(
        &scratch.0,
        &[
            wf::IntakePrefill {
                field: "subject".into(),
                answer: "Git branches".into(),
            },
            wf::IntakePrefill {
                field: "beats".into(),
                answer: "Predict\nCheck\nCheck".into(),
            },
            wf::IntakePrefill {
                field: "key-points".into(),
                answer: "Pointers\nSnapshots".into(),
            },
        ],
    )
    .unwrap();
    let mut form = editor();
    form.bible.subject = "Unfinished work".into();
    form.dirty = true;
    form.path = scratch.0.display().to_string();
    form.load();
    assert_eq!(form.bible.subject, "Unfinished work");
    let (draft, source) = form.pending.take().unwrap();
    assert_eq!(source.as_deref(), Some(scratch.0.as_path()));
    assert_eq!(draft.subject, "Git branches");
    assert_eq!(draft.key_points, ["Pointers", "Snapshots"]);
    let titles: Vec<_> = draft
        .beats
        .iter()
        .map(|b| (b.id.as_str(), b.title.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("beat-1", "Predict"),
            ("beat-2", "Check"),
            ("beat-3", "Check")
        ]
    );
    assert!(draft.beats.iter().all(|b| b.narration.is_empty()));
}

#[test]
fn a_newer_bible_is_refused_before_it_replaces_the_current_draft() {
    let scratch = Scratch::new();
    let mut bible = blank("explainer");
    bible.v = wf::SCHEMA_V + 1;
    wf::save_bible(&scratch.0, &bible).unwrap();
    let mut form = editor();
    form.bible.subject = "Keep this".into();
    form.path = scratch.0.join(wf::BIBLE_FILE).display().to_string();
    form.load();
    assert!(form.feedback.contains("schema v2"), "{}", form.feedback);
    assert_eq!(form.bible.subject, "Keep this");
    assert!(form.pending.is_none());
}

#[test]
fn reopened_bibles_keep_references_narration_and_order_across_distinct_runs() {
    let scratch = Scratch::new();
    let source = scratch.0.join("original");
    let inbox = scratch.0.join("inbox");
    let mut bible = blank("explainer");
    bible.id = "branch-demo".into();
    bible.subject = "What moves on commit?".into();
    bible.audience = "Developers".into();
    bible.tone = "An experiment".into();
    bible.format = "short".into();
    bible.beats = vec![beat(1, "Predict".into()), beat(2, "Observe".into())];
    bible.beats[0].narration = "Make your prediction.".into();
    bible.beats[0].brief = "Two branches share B.".into();
    bible.beats[1].narration = "Only lesson moves.".into();
    bible.beats[1].role = "reveal".into();
    bible.style_refs = vec![
        "storyboard.png".into(),
        "assets/pointer.png".into(),
        "Amber and mint".into(),
        "https://example.org/reference".into(),
    ];
    bible.avoid = vec!["Colour alone".into()];
    std::fs::create_dir_all(source.join("assets")).unwrap();
    std::fs::write(source.join("storyboard.png"), b"storyboard art").unwrap();
    std::fs::write(source.join("assets/pointer.png"), b"pointer art").unwrap();
    wf::save_bible(&source, &bible).unwrap();
    let mut app = Composer::default();
    app.open_intake_source(&source.join(wf::BIBLE_FILE));
    let (first, doc) = app.intake.as_ref().unwrap().documents().unwrap();
    assert_eq!(first, bible);
    app.run_workflow_doc(&doc, Some((&first, Some(&source))), &inbox)
        .unwrap();
    let first_dir = app.wf_run.as_ref().unwrap().dir.clone();
    assert_eq!(wf::load_workflow(&first_dir).unwrap(), doc);
    assert_eq!(wf::load_bible(&first_dir).unwrap(), bible);
    assert_eq!(
        std::fs::read(first_dir.join("assets/pointer.png")).unwrap(),
        b"pointer art"
    );

    app.open_intake_source(&first_dir);
    let form = app.intake.as_mut().unwrap();
    form.bible.beats.swap(0, 1);
    let (second, doc) = form.documents().unwrap();
    app.run_workflow_doc(&doc, Some((&second, Some(&first_dir))), &inbox)
        .unwrap();
    let second_dir = &app.wf_run.as_ref().unwrap().dir;
    assert_ne!(&first_dir, second_dir);
    assert_eq!(
        wf::load_bible(second_dir).unwrap().beats[0].narration,
        "Only lesson moves."
    );
    let slots = wf::load_board(second_dir).unwrap().slots;
    assert_eq!(
        slots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["beat-2", "beat-1"]
    );
    assert_eq!(
        std::fs::read(second_dir.join("storyboard.png")).unwrap(),
        b"storyboard art"
    );
    assert_eq!(wf::load_bible(&source).unwrap(), bible);
    assert_eq!(wf::load_bible(&first_dir).unwrap(), bible);
    assert_eq!(library_choices(&inbox).unwrap().len(), 2);
}

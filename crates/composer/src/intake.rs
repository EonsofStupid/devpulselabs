//! Native production-bible intake for the Workflows tab.
use super::{cl, Composer, NodeMetadata, PilotId, PilotKey, Role, Tab, UiPilotExt};
use dpl_workflows::{self as wf, BibleBeat, BibleDoc, IntakeSpec, WorkflowDoc};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

pub(super) struct Editor {
    pub(super) open: bool,
    spec: IntakeSpec,
    bible: BibleDoc,
    path: String,
    /// The system's open dialog while it is up (Open…).
    pick: Option<dpl_files::FilePick>,
    dirty: bool,
    source_dir: Option<PathBuf>,
    pending: Option<(BibleDoc, Option<PathBuf>)>,
    feedback: String,
    choices: Vec<PathBuf>,
    scan: Option<Receiver<Result<Vec<PathBuf>, String>>>,
}

impl Composer {
    pub(super) fn start_intake(&mut self, workflow: &WorkflowDoc) {
        if let Some(editor) = &mut self.intake {
            editor.open = true;
        } else if let Some(spec) = &workflow.intake {
            self.intake = Some(Editor::new(&workflow.id, spec.clone()));
        }
    }

    /// Bring a chosen saved bible or a promoted chat board into the same editor.
    pub(crate) fn open_intake_source(&mut self, path: &Path) {
        self.tab = Tab::Workflows;
        if let Some(doc) = wf::find("explainer") {
            self.start_intake(&doc);
        }
        if let Some(editor) = &mut self.intake {
            editor.path = path.display().to_string();
            editor.load();
        }
    }

    pub(super) fn submit_intake(&mut self) {
        let Some(editor) = &self.intake else { return };
        let source = editor.source_dir.clone();
        let result = editor.documents().and_then(|(bible, doc)| {
            self.run_workflow_doc(
                &doc,
                Some((&bible, source.as_deref())),
                &Self::content_root().join("inbox"),
            )
        });
        if let Some(editor) = &mut self.intake {
            match result {
                Ok(_) => {
                    editor.dirty = false;
                    editor.open = false;
                }
                Err(error) => editor.feedback = error,
            }
        }
    }
}

/// Reserve the destination before any stage writes, including concurrent runs.
pub(super) fn reserve_run(inbox: &Path, id: &str) -> Result<PathBuf, String> {
    let inbox = dpl_doc::writable(inbox).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&inbox).map_err(|e| format!("Opening {}: {e}", inbox.display()))?;
    let stem = format!("workflow-{id}");
    loop {
        let dir = wf::fresh_dir(&inbox, &stem);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && dir.exists() => continue,
            Err(e) => return Err(format!("Creating {}: {e}", dir.display())),
        }
    }
}

/// Copy local reference files relative to their bible, retaining their relative names.
pub(super) fn save_inputs(
    dir: &Path,
    bible: &BibleDoc,
    source: Option<&Path>,
    doc: &WorkflowDoc,
) -> Result<(), String> {
    let mut saved = bible.clone();
    if let Some(source) = source {
        let root = source.canonicalize().map_err(|e| e.to_string())?;
        let mut copied = std::collections::BTreeMap::new();
        for (i, reference) in saved.style_refs.iter_mut().enumerate() {
            let rel = Path::new(reference);
            if rel.is_absolute() || reference.contains("://") {
                continue;
            }
            let from = source.join(rel);
            if !from.is_file() {
                continue;
            }
            let actual = from.canonicalize().map_err(|e| e.to_string())?;
            if !actual.starts_with(&root) {
                return Err(format!(
                    "Reference {reference} resolves outside the source folder."
                ));
            }
            if let Some(prior) = copied.get(&actual) {
                reference.clone_from(prior);
                continue;
            }
            let name = rel
                .file_name()
                .ok_or("The style reference needs a file name.")?;
            let mut destination = dir.join(rel);
            // A reference can share a name with a generated document or slide.
            let top = rel
                .components()
                .find_map(|part| match part {
                    std::path::Component::Normal(name) => {
                        Some(name.to_string_lossy().to_ascii_lowercase())
                    }
                    _ => None,
                })
                .unwrap_or_default();
            if destination.exists()
                || !rel.components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                })
                || top.starts_with("bible.json")
                || top.starts_with("workflow.json")
                || top.starts_with("storyboard.json")
                || matches!(top.as_str(), "slides" | "comp")
            {
                destination = dir.join("references").join(i.to_string()).join(name);
            }
            let parent = destination
                .parent()
                .ok_or("Invalid reference destination.")?;
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            let mut output = std::fs::File::create_new(&destination)
                .map_err(|e| format!("Saving {reference}: {e}"))?;
            let mut input =
                std::fs::File::open(&actual).map_err(|e| format!("Reading {reference}: {e}"))?;
            std::io::copy(&mut input, &mut output)
                .map_err(|e| format!("Copying {reference}: {e}"))?;
            *reference = destination
                .strip_prefix(dir)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            copied.insert(actual, reference.clone());
        }
    }
    wf::save_workflow(dir, doc)
        .and_then(|()| wf::save_bible(dir, &saved))
        .map_err(|e| e.to_string())
}

fn beat(number: usize, title: String) -> BibleBeat {
    BibleBeat {
        id: format!("beat-{number}"),
        role: "beat".into(),
        title,
        brief: String::new(),
        narration: String::new(),
    }
}

fn blank(workflow: &str) -> BibleDoc {
    BibleDoc {
        v: wf::SCHEMA_V,
        id: String::new(),
        workflow: workflow.into(),
        subject: String::new(),
        audience: String::new(),
        tone: String::new(),
        style_refs: Vec::new(),
        key_points: Vec::new(),
        avoid: Vec::new(),
        format: "standard".into(),
        beats: vec![beat(1, String::new())],
    }
}

fn source_file(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("Choose a library document or enter its full path.".into());
    }
    if path.is_dir() {
        let mut found = [wf::BIBLE_FILE, wf::PREFILL_FILE]
            .into_iter()
            .map(|name| path.join(name))
            .filter(|file| file.is_file());
        let first = found.next().ok_or_else(|| {
            "Choose a folder containing bible.json or intake-prefill.json.".to_owned()
        })?;
        return if found.next().is_some() {
            Err("Both documents are here. Choose bible.json or intake-prefill.json by its full path.".into())
        } else {
            Ok(first)
        };
    }
    Ok(path.to_owned())
}

fn read_draft(path: &Path, workflow: &str) -> Result<BibleDoc, String> {
    let dir = path.parent().ok_or("Choose a production document.")?;
    match path.file_name().and_then(|name| name.to_str()) {
        Some(wf::BIBLE_FILE) => {
            let bible = wf::load_bible(dir).map_err(|e| e.to_string())?;
            if bible.workflow != workflow {
                return Err(format!(
                    "This bible belongs to the {} workflow.",
                    bible.workflow
                ));
            }
            Ok(bible)
        }
        Some(wf::PREFILL_FILE) => {
            let mut bible = blank(workflow);
            for item in wf::load_intake_prefill(dir)
                .map_err(|e| e.to_string())?
                .answers
            {
                match item.field.as_str() {
                    "subject" => bible.subject = item.answer,
                    "key-points" => {
                        bible.key_points = item.answer.lines().map(str::to_owned).collect()
                    }
                    "beats" => {
                        let beats = item
                            .answer
                            .lines()
                            .enumerate()
                            .map(|(i, title)| beat(i + 1, title.into()))
                            .collect::<Vec<_>>();
                        if !beats.is_empty() {
                            bible.beats = beats;
                        }
                    }
                    field => {
                        return Err(format!(
                            "This version cannot import the promoted field {field}."
                        ))
                    }
                }
            }
            Ok(bible)
        }
        _ => Err("Choose bible.json or intake-prefill.json.".into()),
    }
}

fn library_choices(inbox: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match std::fs::read_dir(inbox) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("Reading {}: {e}", inbox.display())),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            paths.extend(
                [wf::BIBLE_FILE, wf::PREFILL_FILE]
                    .map(|name| entry.path().join(name))
                    .into_iter()
                    .filter(|file| file.is_file()),
            );
        }
    }
    paths.sort();
    Ok(paths)
}

impl Editor {
    fn new(workflow: &str, spec: IntakeSpec) -> Self {
        Self {
            open: true,
            spec,
            bible: blank(workflow),
            path: String::new(),
            pick: None,
            dirty: false,
            source_dir: None,
            pending: None,
            feedback: String::new(),
            choices: Vec::new(),
            scan: None,
        }
    }

    fn documents(&self) -> Result<(BibleDoc, WorkflowDoc), String> {
        let mut bible = self.bible.clone();
        for list in [
            &mut bible.style_refs,
            &mut bible.avoid,
            &mut bible.key_points,
        ] {
            list.retain(|line| !line.trim().is_empty());
        }
        if bible.id.is_empty() {
            bible.id = wf::taxonomy::slug(&bible.subject).unwrap_or_else(|| "video".into());
        }
        let doc = wf::tailor(&bible).map_err(|issues| {
            issues
                .into_iter()
                .map(|issue| format!("{}: {}", issue.path, issue.message))
                .collect::<Vec<_>>()
                .join("\n")
        })?;
        Ok((bible, doc))
    }

    fn offer(&mut self, draft: BibleDoc, source: Option<PathBuf>) {
        self.choices.clear();
        self.feedback.clear();
        if self.dirty {
            self.pending = Some((draft, source));
        } else {
            self.bible = draft;
            self.source_dir = source;
            self.pending = None;
        }
    }

    fn load(&mut self) {
        let selected = Path::new(self.path.trim().trim_matches('"'));
        match source_file(selected).and_then(|file| {
            let draft = read_draft(&file, &self.bible.workflow)?;
            Ok((draft, file.parent().map(Path::to_owned)))
        }) {
            Ok((draft, source)) => self.offer(draft, source),
            Err(error) => self.feedback = error,
        }
    }

    fn inputs(&mut self, ui: &mut egui::Ui) {
        for field in &self.spec.fields {
            ui.add_space(cl::space::S2);
            ui.label(&field.ask);
            let id = control(&field.id);
            let label = &field.ask;
            self.dirty |= match field.id.as_str() {
                "subject" => edit(ui, id, label, &mut self.bible.subject, false),
                "audience" => edit(ui, id, label, &mut self.bible.audience, false),
                "tone" => edit(ui, id, label, &mut self.bible.tone, false),
                "style-refs" => list_edit(ui, id, label, &mut self.bible.style_refs),
                "key-points" => list_edit(ui, id, label, &mut self.bible.key_points),
                "avoid" => list_edit(ui, id, label, &mut self.bible.avoid),
                "format" => {
                    ui.horizontal_wrapped(|ui| {
                        let mut changed = false;
                        for profile in wf::format_profiles() {
                            let r = cl::tip(
                                ui.selectable_label(self.bible.format == profile.id, profile.label),
                                profile.blurb,
                            );
                            ui.pilot_track(
                                &r,
                                NodeMetadata::new(
                                    control(&format!("format-{}", profile.id)),
                                    Role::Button,
                                    profile.label,
                                ),
                            );
                            if r.clicked() {
                                self.bible.format = profile.id.into();
                                changed = true;
                            }
                        }
                        changed
                    })
                    .inner
                }
                "beats" => edit_beats(ui, &mut self.bible.beats),
                _ => {
                    ui.label("This build cannot edit this field.");
                    false
                }
            };
        }
    }

    fn show_sources(&mut self, ui: &mut egui::Ui) {
        if let Some(scan) = &self.scan {
            if let Ok(result) = scan.try_recv() {
                self.scan = None;
                match result {
                    Ok(paths) if paths.is_empty() => {
                        self.feedback =
                            "No saved bibles or promoted boards in the library inbox yet.".into();
                    }
                    Ok(paths) => self.choices = paths,
                    Err(e) => self.feedback = e,
                }
            }
        }
        if self.choices.is_empty() {
            return;
        }
        ui.label("Choose a library document");
        let selection = egui::ScrollArea::vertical()
            .id_salt("intake-sources")
            .max_height(130.0)
            .show(ui, |ui| {
                for file in &self.choices {
                    let parent = file.parent().and_then(Path::file_name).unwrap_or_default();
                    let label = format!(
                        "{} / {}",
                        parent.to_string_lossy(),
                        file.file_name().unwrap_or_default().to_string_lossy()
                    );
                    if ui
                        .button(label)
                        .on_hover_text(file.display().to_string())
                        .clicked()
                    {
                        return Some(file.clone());
                    }
                }
                None
            })
            .inner;
        if let Some(path) = selection {
            self.path = path.display().to_string();
            self.load();
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let mut submit = false;
        ui.horizontal_wrapped(|ui| {
            if button(ui, "back", "‹ Workflows", "Return to the workflow list. This draft stays open.") { self.open = false; }
            ui.heading("Production bible");
            if button(ui, "save", "Create storyboard", "Save a new production bible, tailored workflow and storyboard, then run the stages.") {
                submit = self.pending.is_none();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                "blank",
                "Blank draft",
                "Start with an empty production bible.",
            ) {
                self.offer(blank(&self.bible.workflow), None);
            }
            if button(
                ui,
                "library",
                "From library…",
                "Choose a saved bible or a promoted brainstorm from your inbox.",
            ) && self.scan.is_none()
            {
                self.choices.clear();
                self.feedback.clear();
                let (tx, rx) = mpsc::channel();
                self.scan = Some(rx);
                let inbox = Composer::content_root().join("inbox");
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(library_choices(&inbox));
                    ctx.request_repaint();
                });
            }
        });
        self.show_sources(ui);
        if let Some(pick) = &self.pick {
            match pick.poll() {
                dpl_files::Picked::Waiting => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(100));
                }
                dpl_files::Picked::Cancelled => self.pick = None,
                dpl_files::Picked::Chosen(chosen) => {
                    self.pick = None;
                    if let Some(file) = chosen.into_iter().next() {
                        self.path = file.display().to_string();
                        self.load();
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Document");
            let shown = ui.label(
                egui::RichText::new(if self.path.is_empty() {
                    "none chosen yet"
                } else {
                    self.path.as_str()
                })
                .small()
                .color(cl::ink::MUTED),
            );
            ui.pilot_track(
                &shown,
                NodeMetadata::new(control("path"), Role::Label, "Production document")
                    .value(&self.path),
            );
            if button(
                ui,
                "open",
                if self.pick.is_some() {
                    "Choosing…"
                } else {
                    "Open…"
                },
                "Choose a bible.json or intake-prefill.json anywhere on this computer.",
            ) && self.pick.is_none()
            {
                self.pick = Some(dpl_files::FilePick::open_file(
                    "Open a production bible or promoted board",
                    &[dpl_files::Kind {
                        label: "Production documents",
                        extensions: &["json"],
                    }],
                    None,
                    ui.ctx(),
                ));
            }
        });
        if self.pending.is_some() {
            ui.label("Replace your unsaved edits with the selected draft?");
            ui.horizontal(|ui| {
                if button(ui, "replace", "Replace draft", "Use the selected draft.") {
                    if let Some((draft, source)) = self.pending.take() {
                        self.bible = draft;
                        self.source_dir = source;
                        self.dirty = false;
                    }
                }
                if button(ui, "keep", "Keep editing", "Keep your current edits.") {
                    self.pending = None;
                }
            });
        }
        if !self.feedback.is_empty() {
            ui.colored_label(cl::ink::STRONG, &self.feedback);
        }
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("bible-fields")
            .show(ui, |ui| self.inputs(ui));
        submit
    }
}

fn control(id: &str) -> egui_pilot_ai::PilotPath {
    PilotId::new("composer.intake").child(&PilotKey::new(id))
}

fn button(ui: &mut egui::Ui, id: &str, label: &str, tip: &str) -> bool {
    let (intent, tone) = if id == "save" {
        (cl::Intent::Hero, cl::Tone::Lime)
    } else {
        (cl::Intent::Chrome, cl::Tone::Cyan)
    };
    let r = cl::tip(super::chip(ui, intent, tone, label, ("intake", id)), tip);
    ui.pilot_track(&r, NodeMetadata::new(control(id), Role::Button, label));
    r.clicked()
}

fn edit(
    ui: &mut egui::Ui,
    id: egui_pilot_ai::PilotPath,
    label: &str,
    value: &mut String,
    multi: bool,
) -> bool {
    let field = if multi {
        egui::TextEdit::multiline(value).desired_rows(2)
    } else {
        egui::TextEdit::singleline(value)
    };
    let r = ui.add(field.desired_width(f32::INFINITY));
    ui.pilot_track(
        &r,
        NodeMetadata::new(id, Role::TextInput, label).value(value.as_str()),
    );
    r.changed()
}

fn list_edit(
    ui: &mut egui::Ui,
    id: egui_pilot_ai::PilotPath,
    label: &str,
    values: &mut Vec<String>,
) -> bool {
    let mut text = values.join("\n");
    if edit(ui, id, label, &mut text, true) {
        *values = text.split('\n').map(str::to_owned).collect();
        true
    } else {
        false
    }
}

fn edit_beats(ui: &mut egui::Ui, beats: &mut Vec<BibleBeat>) -> bool {
    let mut changed = false;
    let mut action = None;
    let count = beats.len();
    for (index, beat) in beats.iter_mut().enumerate() {
        ui.push_id((&beat.id, index), |ui| {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Beat {}", index + 1));
                    for (delta, label, enabled) in [
                        (-1_isize, "Move up", index > 0),
                        (1, "Move down", index + 1 < count),
                        (0, "Remove", true),
                    ] {
                        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                            action = Some((index, delta));
                        }
                    }
                });
                for (key, label, value, multi) in [
                    ("title", "Title", &mut beat.title, false),
                    ("brief", "Visual brief", &mut beat.brief, true),
                    ("narration", "Narration", &mut beat.narration, true),
                ] {
                    ui.label(label);
                    changed |= edit(
                        ui,
                        control(&format!("beat-{key}")).child(&PilotKey::new(&beat.id)),
                        label,
                        value,
                        multi,
                    );
                }
            });
        });
    }
    if let Some((index, delta)) = action {
        if delta == 0 {
            beats.remove(index);
        } else {
            beats.swap(index, index.saturating_add_signed(delta));
        }
        changed = true;
    }
    if button(
        ui,
        "add-beat",
        "Add beat",
        "Add a visual and narration at the end of the storyboard.",
    ) {
        let mut number = beats.len() + 1;
        while beats.iter().any(|b| b.id == format!("beat-{number}")) {
            number += 1;
        }
        beats.push(beat(number, String::new()));
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests;

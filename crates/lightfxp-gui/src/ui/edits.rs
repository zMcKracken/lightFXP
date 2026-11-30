// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of FlashFXP "View" and "Edit": the files being edited, the
//! question about one that was saved, and the built-in viewer and editor.

use std::path::PathBuf;

use eframe::egui::{self, Align, Layout, RichText};

use crate::edits::{Edit, EditState, Purpose, Text};
use crate::i18n::I18n;

/// What the user did in the window of the files being edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditsAction {
    /// Asked for a file to be sent to its site.
    Upload(u64),
    /// Asked for a file to be opened again.
    Open(u64),
    /// Asked for a file to be forgotten: no longer watched, its copy removed.
    Forget(u64),
    /// Asked for the list of files edited before to be emptied.
    ClearHistory,
    /// Closed the window.
    Close,
}

/// The key of the name of a state.
fn state_key(state: &EditState) -> &'static str {
    match state {
        EditState::Fetching => "edits-state-fetching",
        EditState::Unchanged => "edits-state-unchanged",
        EditState::Changed => "edits-state-changed",
        EditState::Uploading => "edits-state-uploading",
        EditState::Uploaded => "edits-state-uploaded",
        EditState::Failed(_) => "edits-state-failed",
    }
}

/// Draws the window of the files being viewed and edited, with the files
/// edited before under them. Returns what the user did.
#[must_use]
pub fn active(
    ctx: &egui::Context,
    edits: &[Edit],
    history: &[(String, String)],
    i18n: &I18n,
) -> Vec<EditsAction> {
    let mut actions = Vec::new();
    let mut open = true;
    egui::Window::new(i18n.t("edits-title"))
        .open(&mut open)
        .collapsible(false)
        // To the right, where it does not cover the editor it is about.
        .default_pos([720.0, 90.0])
        .default_width(600.0)
        .show(ctx, |ui| {
            if edits.is_empty() {
                ui.weak(i18n.t("edits-none"));
            }
            egui::Grid::new("edits-active")
                .num_columns(4)
                .striped(true)
                .spacing([14.0, 6.0])
                .show(ui, |ui| {
                    for edit in edits {
                        ui.label(RichText::new(edit.name()).strong())
                            .on_hover_text(String::from_utf8_lossy(&edit.remote));
                        ui.weak(&edit.site);
                        let state = i18n.t(state_key(&edit.state));
                        match &edit.state {
                            EditState::Failed(reason) => {
                                ui.colored_label(ui.visuals().error_fg_color, state)
                                    .on_hover_text(reason);
                            }
                            EditState::Changed => {
                                ui.colored_label(ui.visuals().warn_fg_color, state);
                            }
                            _ => {
                                ui.label(state);
                            }
                        }
                        ui.horizontal(|ui| {
                            let sendable = edit.purpose == Purpose::Edit
                                && matches!(
                                    edit.state,
                                    EditState::Changed
                                        | EditState::Unchanged
                                        | EditState::Uploaded
                                        | EditState::Failed(_)
                                )
                                && edit.local.is_file();
                            if ui
                                .add_enabled(sendable, egui::Button::new(i18n.t("edits-upload")))
                                .clicked()
                            {
                                actions.push(EditsAction::Upload(edit.id));
                            }
                            if ui
                                .add_enabled(
                                    edit.local.is_file(),
                                    egui::Button::new(i18n.t("edits-open")),
                                )
                                .clicked()
                            {
                                actions.push(EditsAction::Open(edit.id));
                            }
                            if ui.button(i18n.t("edits-forget")).clicked() {
                                actions.push(EditsAction::Forget(edit.id));
                            }
                        });
                        ui.end_row();
                    }
                });
            if !history.is_empty() {
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong(i18n.t("edits-history"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(i18n.t("edits-clear-history")).clicked() {
                            actions.push(EditsAction::ClearHistory);
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .max_height(140.0)
                    .show(ui, |ui| {
                        for (site, path) in history {
                            ui.horizontal(|ui| {
                                ui.weak(site);
                                ui.add(egui::Label::new(path).truncate());
                            });
                        }
                    });
            }
        });
    if !open {
        actions.push(EditsAction::Close);
    }
    actions
}

/// Asks whether a file that was saved goes to its site now. Returns the
/// answer, once given.
#[must_use]
pub fn changed_question(ctx: &egui::Context, edit: &Edit, i18n: &I18n) -> Option<bool> {
    let mut decision = None;
    egui::Window::new(i18n.t("edits-changed-title"))
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(440.0);
            ui.label(i18n.t_with(
                "edits-changed-question",
                &[
                    ("name", edit.name().into()),
                    ("site", edit.site.clone().into()),
                ],
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(i18n.t("edits-upload")).clicked() {
                    decision = Some(true);
                }
                if ui.button(i18n.t("edits-not-now")).clicked() {
                    decision = Some(false);
                }
            });
        });
    decision
}

/// The built-in viewer and editor: one file, as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWindow {
    /// The file on this computer.
    pub path: PathBuf,
    /// What the window is called: the file's name.
    pub title: String,
    /// The text, as typed so far.
    pub text: String,
    /// Whether it may be changed and saved: not when only viewing, and
    /// never for what is not text.
    pub editable: bool,
    /// Whether what is typed differs from what is in the file.
    pub unsaved: bool,
    /// The key of a message in place of the text, or about it.
    pub note: Option<&'static str>,
    /// What saving failed with.
    pub problem: Option<String>,
}

/// What the user did in the built-in window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAction {
    /// Asked for what is typed to be written to the file.
    Save,
    /// Closed the window.
    Close,
}

impl TextWindow {
    /// A window on `path`, for viewing or for editing.
    #[must_use]
    pub fn open(path: PathBuf, editable: bool) -> Self {
        let title = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let (text, editable, note) = match crate::edits::read_text(&path) {
            Text::Plain(text) => (text, editable, None),
            // Shown as well as it can be; writing it back would spoil it.
            Text::NotText(shown) => (shown, false, Some("text-not-text")),
            Text::TooLarge => (String::new(), false, Some("text-too-large")),
            Text::Unreadable(_) => (String::new(), false, Some("text-unreadable")),
        };
        Self {
            path,
            title,
            text,
            editable,
            unsaved: false,
            note,
            problem: None,
        }
    }

    /// Writes what is typed to the file.
    pub fn save(&mut self) {
        if !self.editable {
            return;
        }
        match std::fs::write(&self.path, &self.text) {
            Ok(()) => {
                self.unsaved = false;
                self.problem = None;
            }
            Err(error) => self.problem = Some(error.to_string()),
        }
    }
}

/// Draws a built-in viewer or editor window and returns what the user did.
pub fn text_window(
    ctx: &egui::Context,
    window: &mut TextWindow,
    index: usize,
    i18n: &I18n,
) -> Vec<TextAction> {
    let mut actions = Vec::new();
    let mut open = true;
    // Down and to the right, and back to the start after a dozen.
    let step = f32::from(u8::try_from(index % 12).unwrap_or(0));
    let title = if window.unsaved {
        format!("{} *", window.title)
    } else {
        window.title.clone()
    };
    egui::Window::new(title)
        .id(egui::Id::unique(("text-window", index)))
        .open(&mut open)
        .collapsible(false)
        // Each a little further down than the one before, so that none hides another.
        .default_pos([30.0 + 26.0 * step, 90.0 + 26.0 * step])
        .default_width(660.0)
        .default_height(460.0)
        .show(ctx, |ui| {
            let mut named = None;
            ui.horizontal(|ui| {
                if window.editable {
                    if ui
                        .add_enabled(window.unsaved, egui::Button::new(i18n.t("action-save")))
                        .clicked()
                    {
                        actions.push(TextAction::Save);
                    }
                } else {
                    ui.weak(i18n.t("text-read-only"));
                }
                // The file's name is what the text below is called.
                named = Some(ui.weak(&window.title).id);
                if let Some(note) = window.note {
                    ui.colored_label(ui.visuals().warn_fg_color, i18n.t(note));
                }
                if let Some(problem) = &window.problem {
                    ui.colored_label(ui.visuals().error_fg_color, problem);
                }
            });
            ui.separator();
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let shown = if window.editable {
                        ui.add(
                            egui::TextEdit::multiline(&mut window.text)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        )
                    } else {
                        // Read, selected and copied, never changed.
                        let mut copy = window.text.as_str();
                        ui.add(
                            egui::TextEdit::multiline(&mut copy)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        )
                    };
                    let shown = match named {
                        Some(name) => shown.labelled_by(name),
                        None => shown,
                    };
                    if window.editable && shown.changed() {
                        window.unsaved = true;
                    }
                });
        });
    if !open {
        actions.push(TextAction::Close);
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_window_saves_text_and_never_what_is_not_text() {
        let folder =
            std::env::temp_dir().join(format!("lightfxp-textwindow-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();

        let notes = folder.join("notes.txt");
        std::fs::write(&notes, "one\n").unwrap();
        let mut editor = TextWindow::open(notes.clone(), true);
        assert_eq!(
            (editor.title.as_str(), editor.text.as_str()),
            ("notes.txt", "one\n")
        );
        assert!(editor.editable && !editor.unsaved && editor.note.is_none());
        editor.text.push_str("two\n");
        editor.unsaved = true;
        editor.save();
        assert!(!editor.unsaved && editor.problem.is_none());
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "one\ntwo\n");

        // Only looked at: nothing is written whatever happens to the text.
        let mut viewer = TextWindow::open(notes.clone(), false);
        viewer.text = "spoiled".to_owned();
        viewer.save();
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), "one\ntwo\n");

        // Not text: shown, with a note, and not editable even when asked to edit.
        let binary = folder.join("data.bin");
        std::fs::write(&binary, [0xff, 0x00, 0xfe]).unwrap();
        let mut not_text = TextWindow::open(binary.clone(), true);
        assert!(!not_text.editable);
        assert_eq!(not_text.note, Some("text-not-text"));
        not_text.save();
        assert_eq!(std::fs::read(&binary).unwrap(), [0xff, 0x00, 0xfe]);

        // A file that is not there.
        let gone = TextWindow::open(folder.join("gone.txt"), true);
        assert!(!gone.editable);
        assert_eq!(gone.note, Some("text-unreadable"));

        // The file cannot be written: said, and what was typed stays unsaved.
        let mut lost = TextWindow::open(notes.clone(), true);
        lost.path = folder.join("no/such/folder/notes.txt");
        lost.unsaved = true;
        lost.save();
        assert!(lost.unsaved && lost.problem.is_some());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn every_state_has_a_name() {
        let i18n = I18n::new(crate::Language::English);
        for state in [
            EditState::Fetching,
            EditState::Unchanged,
            EditState::Changed,
            EditState::Uploading,
            EditState::Uploaded,
            EditState::Failed("why".to_owned()),
        ] {
            assert!(
                i18n.has(crate::Language::English, state_key(&state)),
                "{state:?}"
            );
        }
        for key in [
            "text-not-text",
            "text-too-large",
            "text-unreadable",
            "text-read-only",
        ] {
            assert!(i18n.has(crate::Language::English, key), "{key}");
        }
    }
}

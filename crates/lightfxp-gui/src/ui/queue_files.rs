// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Save Queue", "Load Queue" and the queue left from the last
//! run: queues kept as files in the data folder, by name.

use std::path::{Path, PathBuf};

use eframe::egui::{self, RichText};

use crate::i18n::I18n;

/// What the files of saved queues end with.
const EXTENSION: &str = ".queue.toml";

/// A name typed for a saved queue, if it can be the name of a file here
/// and everywhere else: letters, digits, spaces, dots, dashes and
/// underscores, not starting with a dot.
#[must_use]
pub fn safe_name(typed: &str) -> Option<String> {
    let name = typed.trim();
    let allowed = |character: char| character.is_alphanumeric() || " .-_".contains(character);
    (!name.is_empty() && !name.starts_with('.') && name.chars().all(allowed))
        .then(|| name.to_owned())
}

/// The file a saved queue of that name is kept in.
#[must_use]
pub fn file_of(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}{EXTENSION}"))
}

/// The names of the queues saved in a folder, in order.
#[must_use]
pub fn saved_queues(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.strip_suffix(EXTENSION).map(str::to_owned)
        })
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// The window that asks under which name to save the queue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveQueueWindow {
    /// The name, as typed.
    pub name: String,
    /// The message about a name that cannot be used.
    pub problem: Option<&'static str>,
}

/// The window that lists the saved queues.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadQueueWindow {
    /// The saved queues, by name.
    pub names: Vec<String>,
    /// The one being asked about before it is deleted.
    pub deleting: Option<String>,
}

/// What the user did about the files of queues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueFilesAction {
    /// Asked for the queue to be saved under the name typed.
    Save,
    /// Gave up saving.
    CancelSave,
    /// Asked for a saved queue to take the place of the queue.
    Load(String),
    /// Asked for a saved queue to be deleted.
    Delete(String),
    /// Answered the question about deleting one.
    ConfirmDelete(bool),
    /// Closed the list of saved queues.
    CloseLoad,
}

/// What to do with the queue left from the last run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreAnswer {
    /// Put it back.
    Restore,
    /// Throw it away.
    Delete,
    /// Leave it for now.
    Later,
}

/// Draws the window that asks for the name to save the queue under.
#[must_use]
pub fn save_window(
    ctx: &egui::Context,
    window: &mut SaveQueueWindow,
    i18n: &I18n,
) -> Vec<QueueFilesAction> {
    let mut actions = Vec::new();
    egui::Window::new(i18n.t("queue-save-title"))
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(400.0);
            let label = ui.label(i18n.t("queue-save-name")).id;
            let field = ui
                .add(egui::TextEdit::singleline(&mut window.name).desired_width(320.0))
                .labelled_by(label);
            let entered =
                field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if let Some(problem) = window.problem {
                ui.colored_label(ui.visuals().error_fg_color, i18n.t(problem));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(i18n.t("action-save")).clicked() || entered {
                    actions.push(QueueFilesAction::Save);
                }
                if ui.button(i18n.t("action-cancel")).clicked() {
                    actions.push(QueueFilesAction::CancelSave);
                }
            });
        });
    actions
}

/// Draws the list of saved queues, and the question about deleting one.
#[must_use]
pub fn load_window(
    ctx: &egui::Context,
    window: &LoadQueueWindow,
    i18n: &I18n,
) -> Vec<QueueFilesAction> {
    let mut actions = Vec::new();
    let mut open = true;
    egui::Window::new(i18n.t("queue-load-title"))
        .open(&mut open)
        .collapsible(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            if window.names.is_empty() {
                ui.weak(i18n.t("queue-load-none"));
            }
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    egui::Grid::new("saved-queues")
                        .num_columns(2)
                        .striped(true)
                        .spacing([16.0, 6.0])
                        .show(ui, |ui| {
                            for name in &window.names {
                                ui.label(RichText::new(name).strong());
                                ui.horizontal(|ui| {
                                    if ui.button(i18n.t("queue-load-go")).clicked() {
                                        actions.push(QueueFilesAction::Load(name.clone()));
                                    }
                                    if ui.button(i18n.t("action-delete")).clicked() {
                                        actions.push(QueueFilesAction::Delete(name.clone()));
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });
        });
    if !open {
        actions.push(QueueFilesAction::CloseLoad);
    }
    if let Some(name) = &window.deleting {
        egui::Window::new(i18n.t("action-delete"))
            .id(egui::Id::unique("delete-saved-queue"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_max_width(400.0);
                ui.label(i18n.t_with(
                    "queue-delete-saved-question",
                    &[("name", name.clone().into())],
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t("queue-delete-saved-go")).clicked() {
                        actions.push(QueueFilesAction::ConfirmDelete(true));
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        actions.push(QueueFilesAction::ConfirmDelete(false));
                    }
                });
            });
    }
    actions
}

/// Asks what to do with the queue left from the last run: `count` items.
/// With `confirming`, asks instead whether it is really to be thrown away.
#[must_use]
pub fn restore_window(
    ctx: &egui::Context,
    count: usize,
    confirming: bool,
    i18n: &I18n,
) -> Option<RestoreAnswer> {
    let mut answer = None;
    egui::Window::new(i18n.t("queue-restore-title"))
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(440.0);
            if confirming {
                ui.label(i18n.t("queue-restore-delete-question"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t("queue-delete-saved-go")).clicked() {
                        answer = Some(RestoreAnswer::Delete);
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        answer = Some(RestoreAnswer::Later);
                    }
                });
                return;
            }
            ui.label(i18n.t_with("queue-restore-question", &[("count", count.into())]));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(i18n.t("queue-restore-yes")).clicked() {
                    answer = Some(RestoreAnswer::Restore);
                }
                if ui.button(i18n.t("queue-restore-delete")).clicked() {
                    answer = Some(RestoreAnswer::Delete);
                }
                if ui.button(i18n.t("queue-restore-later")).clicked() {
                    answer = Some(RestoreAnswer::Later);
                }
            });
        });
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_for_a_saved_queue_is_one_that_can_be_a_file_anywhere() {
        assert_eq!(safe_name("  night run  ").as_deref(), Some("night run"));
        assert_eq!(
            safe_name("2026-11-30_v1.2").as_deref(),
            Some("2026-11-30_v1.2")
        );
        assert_eq!(safe_name("notte è").as_deref(), Some("notte è"));
        for wrong in [
            "", "   ", ".hidden", "../up", "a/b", "a\\b", "what?", "star*", "a:b",
        ] {
            assert_eq!(safe_name(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_saved_queues_of_a_folder_are_listed_by_name() {
        let folder =
            std::env::temp_dir().join(format!("lightfxp-queues-test-{}", std::process::id()));
        // A folder that is not there has none.
        assert!(saved_queues(&folder).is_empty());
        std::fs::create_dir_all(&folder).unwrap();
        for file in [
            "night.queue.toml",
            "Archive.queue.toml",
            "notes.txt",
            "queue.toml",
            "half.queue.tmp",
        ] {
            std::fs::write(folder.join(file), "").unwrap();
        }
        assert_eq!(saved_queues(&folder), ["Archive", "night"]);
        assert_eq!(file_of(&folder, "night"), folder.join("night.queue.toml"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}

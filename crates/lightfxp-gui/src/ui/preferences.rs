// SPDX-License-Identifier: GPL-3.0-or-later

//! The Preferences window: every setting there is, by section, with a
//! search across all of them.
//!
//! Nothing here knows the settings one by one. The configuration describes
//! each of its settings (its name, how it is edited, the alternatives of a
//! choice) and this window draws what it is told: a tick box, a number, a
//! line of text, a list, a choice. A setting added to the configuration
//! appears here by itself, and a test fails until it has a label in every
//! language.
//!
//! The settings are edited as a copy in the form a file would hold them.
//! Nothing changes until "OK" or "Apply", and a copy that would not be a
//! valid file is not saved.

use std::collections::BTreeMap;

use eframe::egui;
use lightfxp_config::settings::Section;
use lightfxp_config::{Described, Kind, Settings, SiteOptions};
use serde::Deserialize as _;

use crate::i18n::I18n;
use crate::profile::Profile;

/// The state of the Preferences window.
#[derive(Default)]
pub struct Preferences {
    /// Whether the window is shown.
    pub open: bool,
    /// The section shown, by its name in the file.
    pub section: String,
    /// Text typed in the search box: options of every section that match.
    pub search: String,
    /// The settings being edited, as the file would hold them.
    draft: toml::Table,
    /// The text of settings edited as text while it is being typed, and
    /// what is wrong with it if it cannot be read.
    typed: BTreeMap<(String, String), (String, Option<String>)>,
    /// What to tell the user: a save that failed, or that it worked.
    pub message: Option<String>,
}

/// The name of a setting's label among the translations.
#[must_use]
pub fn label_key(section: &str, key: &str) -> String {
    format!("opt-{section}-{key}")
}

/// The name of an alternative's label among the translations.
#[must_use]
pub fn choice_key(name: &str) -> String {
    format!("choice-{name}")
}

/// What an alternative of a setting is called. The same name means the same
/// thing nearly everywhere ("auto", "never"); where it does not ("list" is a
/// command for one setting and a way of showing files for another) the
/// setting has a label of its own for it.
#[must_use]
pub fn choice_label(i18n: &I18n, section: &str, key: &str, name: &str) -> String {
    let own = format!("choice-{section}-{key}-{name}");
    if i18n.has(i18n.language(), &own) || i18n.has(crate::Language::English, &own) {
        i18n.t(&own)
    } else {
        i18n.t(&choice_key(name))
    }
}

fn as_file(settings: &Settings) -> toml::Table {
    match toml::Value::try_from(settings) {
        Ok(toml::Value::Table(table)) => table,
        _ => toml::Table::new(),
    }
}

/// A value with a structure of its own, as text to edit.
fn structured_text(value: &toml::Value) -> String {
    let mut wrapper = toml::Table::new();
    wrapper.insert("value".to_owned(), value.clone());
    toml::to_string(&wrapper).unwrap_or_default()
}

fn structured_value(text: &str) -> Result<toml::Value, String> {
    let mut wrapper: toml::Table =
        toml::from_str(text).map_err(|error| error.message().to_owned())?;
    wrapper
        .remove("value")
        .ok_or_else(|| "there is no `value`".to_owned())
}

impl Preferences {
    /// Opens the window on a copy of the settings.
    pub fn open_with(&mut self, settings: &Settings) {
        self.draft = as_file(settings);
        self.typed.clear();
        self.message = None;
        self.search.clear();
        if self.section.is_empty() {
            "general".clone_into(&mut self.section);
        }
        self.open = true;
    }

    /// The value a setting has in the copy being edited.
    #[must_use]
    pub fn value(&self, section: &str, key: &str) -> Option<&toml::Value> {
        self.draft.get(section)?.get(key)
    }

    /// Changes a setting in the copy being edited.
    pub fn set(&mut self, section: &str, key: &str, value: toml::Value) {
        if let Some(toml::Value::Table(table)) = self.draft.get_mut(section) {
            table.insert(key.to_owned(), value);
            self.typed.remove(&(section.to_owned(), key.to_owned()));
        }
    }

    /// Whether the copy differs from the settings in use.
    #[must_use]
    pub fn is_changed(&self, settings: &Settings) -> bool {
        self.draft != as_file(settings)
    }

    /// Puts a section back to what a fresh installation has.
    pub fn restore_defaults(&mut self, section: &str) {
        if let Some(fresh) = as_file(&Settings::new()).remove(section) {
            self.draft.insert(section.to_owned(), fresh);
            self.typed.retain(|(of, _), _| of != section);
        }
    }

    /// The settings the copy stands for, if it is a valid file.
    pub fn settings(&self) -> Result<Settings, String> {
        if let Some(((section, key), (_, Some(problem)))) = self
            .typed
            .iter()
            .find(|(_, (_, problem))| problem.is_some())
        {
            return Err(format!("{section}.{key}: {problem}"));
        }
        Settings::deserialize(toml::Value::Table(self.draft.clone()))
            .map_err(|error| error.message().to_owned())
    }

    /// Makes the copy the settings in use and writes them to disk. Returns
    /// whether it did; when it did not, [`Self::message`] says why and the
    /// settings in use are untouched.
    pub fn apply(&mut self, profile: &mut Profile, i18n: &I18n) -> bool {
        match self.settings() {
            Ok(settings) => {
                profile.settings = settings;
                match profile.save_settings() {
                    Ok(()) => {
                        self.message = Some(i18n.t("prefs-saved"));
                        // What is on screen is what was saved, as read back.
                        self.draft = as_file(&profile.settings);
                        self.typed.clear();
                        true
                    }
                    Err(error) => {
                        self.message = Some(error.to_string());
                        false
                    }
                }
            }
            Err(reason) => {
                self.message = Some(i18n.t_with("prefs-invalid", &[("reason", reason.into())]));
                false
            }
        }
    }
}

/// What the user did with the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The settings in use changed: whoever depends on them has to be told.
    Saved,
}

/// Draws the window. Returns what happened.
pub fn show(
    ctx: &egui::Context,
    state: &mut Preferences,
    profile: &mut Profile,
    i18n: &I18n,
) -> Option<Outcome> {
    if !state.open {
        return None;
    }
    let sections = Settings::sections();
    let mut open = true;
    let mut close = false;
    let mut saved = false;
    egui::Window::new(i18n.t("prefs-title"))
        .open(&mut open)
        .collapsible(false)
        .default_size([860.0, 560.0])
        .min_size([640.0, 380.0])
        .show(ctx, |ui| {
            egui::Panel::left("preferences_sections")
                .resizable(true)
                .default_size(190.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.search)
                            .hint_text(i18n.t("prefs-search"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for section in &sections {
                            let title = i18n.t(&format!("prefs-section-{}", section.id));
                            let selected = state.search.is_empty() && state.section == section.id;
                            if ui.selectable_label(selected, title).clicked() {
                                section.id.clone_into(&mut state.section);
                                state.search.clear();
                            }
                        }
                    });
                });
            egui::Panel::bottom("preferences_buttons").show(ui, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(i18n.t("action-ok")).clicked() {
                        saved = state.apply(profile, i18n);
                        close = saved;
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        close = true;
                    }
                    if ui.button(i18n.t("prefs-apply")).clicked() {
                        saved = state.apply(profile, i18n);
                    }
                    if state.search.is_empty()
                        && ui.button(i18n.t("prefs-restore-defaults")).clicked()
                    {
                        let section = state.section.clone();
                        state.restore_defaults(&section);
                    }
                    if let Some(message) = &state.message {
                        ui.weak(message);
                    }
                });
            });
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        body(ui, state, &sections, i18n);
                    });
            });
        });
    state.open = open && !close;
    saved.then_some(Outcome::Saved)
}

/// The options of the section shown, or of every section when searching.
fn body(ui: &mut egui::Ui, state: &mut Preferences, sections: &[Section], i18n: &I18n) {
    let filter = state.search.trim().to_lowercase();
    let mut shown = 0;
    for section in sections {
        if filter.is_empty() && section.id != state.section {
            continue;
        }
        let matching: Vec<&Described> = section
            .settings
            .iter()
            .filter(|setting| {
                filter.is_empty()
                    || i18n
                        .t(&label_key(section.id, setting.key))
                        .to_lowercase()
                        .contains(&filter)
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        shown += matching.len();
        if !filter.is_empty() {
            ui.heading(i18n.t(&format!("prefs-section-{}", section.id)));
        }
        let mut group = "";
        egui::Grid::new(("preferences_grid", section.id))
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                for setting in matching {
                    // The per-site options are many: they come in groups.
                    if section.id == "site" {
                        let of = SiteOptions::group_of(setting.key);
                        if of != group {
                            group = of;
                            ui.strong(i18n.t(&format!("prefs-group-{of}")));
                            ui.end_row();
                        }
                    }
                    row(ui, state, section.id, setting, i18n);
                    ui.end_row();
                }
            });
        ui.add_space(10.0);
    }
    if shown == 0 {
        ui.weak(i18n.t("prefs-nothing-found"));
    }
}

/// One setting: its label, and the widget its kind calls for.
fn row(
    ui: &mut egui::Ui,
    state: &mut Preferences,
    section: &str,
    setting: &Described,
    i18n: &I18n,
) {
    let label = ui.label(i18n.t(&label_key(section, setting.key))).id;
    let Some(toml::Value::Table(table)) = state.draft.get_mut(section) else {
        return;
    };
    let Some(value) = table.get_mut(setting.key) else {
        return;
    };
    match (&setting.kind, value) {
        (Kind::Toggle, toml::Value::Boolean(on)) => {
            ui.checkbox(on, "").labelled_by(label);
        }
        (Kind::Number { max }, toml::Value::Integer(number)) => {
            let most = i64::try_from(*max).unwrap_or(i64::MAX);
            ui.add(egui::DragValue::new(number).range(0..=most))
                .labelled_by(label);
        }
        (Kind::Text, toml::Value::String(text)) => {
            ui.add(egui::TextEdit::singleline(text).desired_width(320.0))
                .labelled_by(label);
        }
        (Kind::Choice(names), toml::Value::String(chosen)) => {
            egui::ComboBox::from_id_salt(("preferences_choice", section, setting.key))
                .selected_text(choice_label(i18n, section, setting.key, chosen))
                .width(220.0)
                .show_ui(ui, |ui| {
                    for name in names {
                        let text = choice_label(i18n, section, setting.key, name);
                        ui.selectable_value(chosen, name.clone(), text);
                    }
                })
                .response
                .labelled_by(label);
        }
        (Kind::List, toml::Value::Array(items)) => {
            // One per line; the list is rebuilt from the text as it is typed.
            let mut text = items
                .iter()
                .filter_map(toml::Value::as_str)
                .collect::<Vec<_>>()
                .join("\n");
            let rows = items.len().clamp(2, 8) + 1;
            let edited = ui
                .add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_width(320.0)
                        .desired_rows(rows)
                        .hint_text(i18n.t("prefs-add-line")),
                )
                .labelled_by(label);
            if edited.changed() {
                // A line being typed is kept even while it is still empty,
                // so that pressing Enter does not swallow the new line.
                *items = text
                    .split('\n')
                    .map(|line| toml::Value::String(line.to_owned()))
                    .collect();
            } else if !edited.has_focus() {
                items.retain(|item| item.as_str().is_some_and(|line| !line.trim().is_empty()));
            }
        }
        (_, value) => {
            // A structure of its own: shown as the file would hold it.
            let slot = (section.to_owned(), setting.key.to_owned());
            let (text, problem) = state
                .typed
                .entry(slot)
                .or_insert_with(|| (structured_text(value), None));
            ui.vertical(|ui| {
                let edited = ui
                    .add(
                        egui::TextEdit::multiline(text)
                            .code_editor()
                            .desired_width(420.0)
                            .desired_rows(3),
                    )
                    .labelled_by(label);
                if edited.changed() {
                    match structured_value(text) {
                        Ok(read) => {
                            *value = read;
                            *problem = None;
                        }
                        Err(reason) => *problem = Some(reason),
                    }
                }
                match problem {
                    Some(reason) => {
                        ui.colored_label(
                            ui.visuals().error_fg_color,
                            i18n.t_with("prefs-invalid", &[("reason", reason.clone().into())]),
                        );
                    }
                    None => {
                        ui.weak(i18n.t("prefs-structured-hint"));
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_values_go_to_text_and_back() {
        let settings = Settings::new();
        let file = as_file(&settings);
        for section in Settings::sections() {
            for setting in &section.settings {
                if setting.kind != Kind::Other {
                    continue;
                }
                let value = &file[section.id][setting.key];
                let text = structured_text(value);
                assert_eq!(
                    structured_value(&text).as_ref(),
                    Ok(value),
                    "{}.{}: {text}",
                    section.id,
                    setting.key
                );
            }
        }
        assert!(structured_value("value = ").is_err());
        assert!(structured_value("other = 1").is_err());
    }

    #[test]
    fn the_copy_is_the_settings_until_something_is_changed() {
        let settings = Settings::new();
        let mut preferences = Preferences::default();
        preferences.open_with(&settings);
        assert!(preferences.open && preferences.section == "general");
        assert!(!preferences.is_changed(&settings));
        assert_eq!(preferences.settings().unwrap(), settings);

        preferences.set("ident", "enabled", toml::Value::Boolean(true));
        preferences.set("ident", "port", toml::Value::Integer(1113));
        assert!(preferences.is_changed(&settings));
        let changed = preferences.settings().unwrap();
        assert!(changed.ident.enabled && changed.ident.port == 1113);

        // A value of the wrong kind, or out of range, is not a valid file.
        preferences.set("ident", "port", toml::Value::Integer(70_000));
        assert!(preferences.settings().is_err());
        preferences.set("ident", "port", toml::Value::String("x".to_owned()));
        assert!(preferences.settings().is_err());

        // Back to a fresh installation, one section at a time.
        preferences.restore_defaults("ident");
        assert!(!preferences.is_changed(&settings));
    }
}

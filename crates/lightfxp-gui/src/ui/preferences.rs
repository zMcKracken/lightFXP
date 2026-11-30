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
    /// Proxy passwords typed, by the name of the profile. They are not
    /// settings: on "Apply" they go to the vault. Blank keeps the stored one.
    pub proxy_passwords: BTreeMap<String, String>,
}

/// FlashFXP's proxy types by their number, 1 to 15. The FTP ones are named
/// by the command the proxy is told where to go with.
const PROXY_KINDS: [&str; 15] = [
    "SOCKS 4",
    "SOCKS 4a",
    "SOCKS 5",
    "HTTP CONNECT",
    "FTP: CheckPoint Firewall 1",
    "FTP: OPEN host:port",
    "FTP: SITE host port",
    "FTP: SITE host:port",
    "FTP: SITE user@host port",
    "FTP: SITE user@host:port",
    "FTP: USER user@host port",
    "FTP: USER user@host:port",
    "FTP: USER user@host proxy-user",
    "FTP: USER proxy-user@host",
    "FTP: Novell Border Manager",
];

fn proxy_kind_name(number: i64) -> &'static str {
    usize::try_from(number - 1)
        .ok()
        .and_then(|index| PROXY_KINDS.get(index))
        .copied()
        .unwrap_or("?")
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
        self.proxy_passwords.clear();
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
                        // The passwords of proxies go to the vault, under
                        // the name the connection looks them up by.
                        let typed = std::mem::take(&mut self.proxy_passwords);
                        let typed: Vec<_> = typed
                            .into_iter()
                            .filter(|(name, password)| !name.is_empty() && !password.is_empty())
                            .collect();
                        if !typed.is_empty() && !profile.vault_is_open() {
                            self.message = Some(i18n.t("prefs-proxy-vault-locked"));
                        }
                        for (name, password) in typed {
                            if let Err(error) =
                                profile.set_secret(&format!("proxy/{name}"), &password)
                            {
                                self.message = Some(error.to_string());
                            }
                        }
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
                // Both ways: a list edited row by row can be wider than
                // the window.
                egui::ScrollArea::both()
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
#[expect(clippy::too_many_lines, reason = "one arm per kind of setting")]
fn row(
    ui: &mut egui::Ui,
    state: &mut Preferences,
    section: &str,
    setting: &Described,
    i18n: &I18n,
) {
    let label = ui.label(i18n.t(&label_key(section, setting.key))).id;
    if section == "proxies" {
        return proxies_row(ui, state, setting.key, label, i18n);
    }
    // Lists with a structure that deserves better than text: each has
    // its columns, and rows that can be added, removed and reordered.
    if let Some((columns, add, fresh)) = list_editor_for(section, setting.key) {
        if let Some(toml::Value::Array(items)) = state
            .draft
            .get_mut(section)
            .and_then(|table| table.get_mut(setting.key))
        {
            rows_editor(
                ui,
                items,
                &columns,
                (add, &fresh),
                (section, setting.key),
                i18n,
            );
        }
        return;
    }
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

/// A column of a list that is edited row by row.
enum Column {
    /// A line of text.
    Text(&'static str, &'static str),
    /// One of some alternatives, by the names they have in files. With
    /// `true`, leaving it out is a choice too ("any").
    Choice(&'static str, &'static str, Vec<String>, bool),
    /// A colour, as `#rrggbb`.
    Colour(&'static str, &'static str),
}

fn alternatives<T: lightfxp_config::Describe>() -> Vec<String> {
    match T::kind() {
        Kind::Choice(names) => names,
        _ => Vec::new(),
    }
}

/// The columns of the lists that have an editor of their own, the label of
/// their "add" button, and what a new row starts as.
fn list_editor_for(section: &str, key: &str) -> Option<(Vec<Column>, &'static str, toml::Table)> {
    use lightfxp_config::rules::{
        DateTest, Highlight, Rule, RuleAction, SizeTest, SkipCompare, SkipEntry, TransferKind,
    };
    let fresh = |value: toml::Value| match value {
        toml::Value::Table(table) => table,
        _ => toml::Table::new(),
    };
    match (section, key) {
        ("rules", "rules") => Some((
            vec![
                Column::Choice(
                    "size",
                    "prefs-rules-size",
                    alternatives::<SizeTest>(),
                    false,
                ),
                Column::Choice(
                    "date",
                    "prefs-rules-date",
                    alternatives::<DateTest>(),
                    false,
                ),
                Column::Choice(
                    "transfer",
                    "prefs-rules-transfer",
                    alternatives::<TransferKind>(),
                    true,
                ),
                Column::Choice(
                    "action",
                    "prefs-rules-action",
                    alternatives::<RuleAction>(),
                    false,
                ),
            ],
            "prefs-rules-add",
            fresh(toml::Value::try_from(Rule::default()).ok()?),
        )),
        ("filters", "skiplist") => Some((
            vec![
                Column::Text("pattern", "prefs-skip-pattern"),
                Column::Choice(
                    "compare",
                    "prefs-skip-compare",
                    alternatives::<SkipCompare>(),
                    false,
                ),
            ],
            "prefs-skip-add",
            fresh(
                toml::Value::try_from(SkipEntry {
                    pattern: String::new(),
                    compare: SkipCompare::Any,
                })
                .ok()?,
            ),
        )),
        ("filters", "highlights") => Some((
            vec![
                Column::Text("mask", "prefs-skip-pattern"),
                Column::Colour("colour", "prefs-highlight-colour"),
            ],
            "prefs-highlight-add",
            fresh(
                toml::Value::try_from(Highlight {
                    mask: String::new(),
                    colour: "#ffc233".to_owned(),
                })
                .ok()?,
            ),
        )),
        _ => None,
    }
}

/// A list edited row by row: a header, the rows with their fields, and for
/// each row the buttons that move it or take it out. Order matters in all
/// of these lists: the first rule, or mask, that matches wins.
fn rows_editor(
    ui: &mut egui::Ui,
    items: &mut Vec<toml::Value>,
    columns: &[Column],
    (add, fresh): (&str, &toml::Table),
    salt: (&str, &str),
    i18n: &I18n,
) {
    enum Change {
        Up(usize),
        Down(usize),
        Remove(usize),
    }
    let mut change = None;
    let count = items.len();
    ui.vertical(|ui| {
        egui::Grid::new(("preferences_rows", salt))
            .num_columns(columns.len() + 1)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                // The headings name the fields under them, for the eye and
                // for a screen reader alike.
                let mut headings = Vec::new();
                if count > 0 {
                    for column in columns {
                        let (Column::Text(_, label)
                        | Column::Choice(_, label, _, _)
                        | Column::Colour(_, label)) = column;
                        headings.push(ui.weak(i18n.t(label)).id);
                    }
                    ui.end_row();
                }
                for (index, item) in items.iter_mut().enumerate() {
                    let Some(row) = item.as_table_mut() else {
                        continue;
                    };
                    for (column, heading) in columns.iter().zip(&headings) {
                        cell(ui, row, column, ((salt, index), *heading), i18n);
                    }
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(index > 0, |ui| {
                            if ui.small_button(i18n.t("prefs-up")).clicked() {
                                change = Some(Change::Up(index));
                            }
                        });
                        ui.add_enabled_ui(index + 1 < count, |ui| {
                            if ui.small_button(i18n.t("prefs-down")).clicked() {
                                change = Some(Change::Down(index));
                            }
                        });
                        if ui.small_button(i18n.t("action-delete")).clicked() {
                            change = Some(Change::Remove(index));
                        }
                    });
                    ui.end_row();
                }
            });
        if ui.button(i18n.t(add)).clicked() {
            items.push(toml::Value::Table(fresh.clone()));
        }
    });
    match change {
        Some(Change::Up(index)) if index > 0 => items.swap(index, index - 1),
        Some(Change::Down(index)) if index + 1 < items.len() => items.swap(index, index + 1),
        Some(Change::Remove(index)) if index < items.len() => {
            items.remove(index);
        }
        _ => {}
    }
}

/// One field of one row.
fn cell(
    ui: &mut egui::Ui,
    row: &mut toml::Table,
    column: &Column,
    (salt, heading): (((&str, &str), usize), egui::Id),
    i18n: &I18n,
) {
    match column {
        Column::Text(key, label) => {
            if let Some(toml::Value::String(text)) = row.get_mut(*key) {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(180.0)
                        .hint_text(i18n.t(label)),
                )
                .labelled_by(heading);
            } else {
                ui.label("");
            }
        }
        Column::Choice(key, _, names, optional) => {
            let current = row
                .get(*key)
                .and_then(toml::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let any = i18n.t("choice-any");
            let shown = if current.is_empty() {
                any.clone()
            } else {
                i18n.t(&choice_key(&current))
            };
            let mut chosen = current.clone();
            egui::ComboBox::from_id_salt(("preferences_cell", salt, *key))
                .selected_text(shown)
                .width(118.0)
                .show_ui(ui, |ui| {
                    if *optional {
                        ui.selectable_value(&mut chosen, String::new(), any);
                    }
                    for name in names {
                        ui.selectable_value(&mut chosen, name.clone(), i18n.t(&choice_key(name)));
                    }
                })
                .response
                .labelled_by(heading);
            if chosen != current {
                if chosen.is_empty() {
                    row.remove(*key);
                } else {
                    row.insert((*key).to_owned(), toml::Value::String(chosen));
                }
            }
        }
        Column::Colour(key, _) => {
            if let Some(toml::Value::String(text)) = row.get_mut(*key) {
                ui.horizontal(|ui| {
                    let mut rgb = crate::theme::parse_colour(text)
                        .map_or([128, 128, 128], |colour| {
                            [colour.r(), colour.g(), colour.b()]
                        });
                    if ui
                        .color_edit_button_srgb(&mut rgb)
                        .labelled_by(heading)
                        .changed()
                    {
                        *text = format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                    }
                    ui.add(egui::TextEdit::singleline(text).desired_width(80.0))
                        .labelled_by(heading);
                });
            }
        }
    }
}

/// The two settings of the Proxy section: the profiles, each with its own
/// fields and its password, and which of them is the default.
fn proxies_row(
    ui: &mut egui::Ui,
    state: &mut Preferences,
    key: &str,
    label: egui::Id,
    i18n: &I18n,
) {
    let Some(toml::Value::Table(table)) = state.draft.get_mut("proxies") else {
        return;
    };
    if key == "default_profile" {
        let names: Vec<String> = table
            .get("profiles")
            .and_then(toml::Value::as_array)
            .map_or_default(|profiles| {
                profiles
                    .iter()
                    .filter_map(|profile| profile.get("name")?.as_str().map(str::to_owned))
                    .collect()
            });
        let Some(toml::Value::String(chosen)) = table.get_mut(key) else {
            return;
        };
        let none = i18n.t("choice-none");
        let shown = if chosen.is_empty() {
            none.clone()
        } else {
            chosen.clone()
        };
        egui::ComboBox::from_id_salt("preferences_default_proxy")
            .selected_text(shown)
            .width(220.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(chosen, String::new(), none);
                for name in names {
                    ui.selectable_value(chosen, name.clone(), name);
                }
            })
            .response
            .labelled_by(label);
        return;
    }
    let Some(toml::Value::Array(profiles)) = table.get_mut("profiles") else {
        return;
    };
    let passwords = &mut state.proxy_passwords;
    ui.vertical(|ui| {
        let mut remove = None;
        for (index, profile) in profiles.iter_mut().enumerate() {
            let Some(profile) = profile.as_table_mut() else {
                continue;
            };
            ui.group(|ui| {
                egui::Grid::new(("preferences_proxy", index))
                    .num_columns(2)
                    .spacing([10.0, 5.0])
                    .show(ui, |ui| {
                        if proxy_fields(ui, profile, passwords, index, i18n) {
                            remove = Some(index);
                        }
                    });
            });
        }
        if let Some(index) = remove {
            profiles.remove(index);
        }
        if ui.button(i18n.t("prefs-proxy-add")).clicked() {
            let mut fresh = toml::Table::new();
            fresh.insert("name".to_owned(), toml::Value::String(String::new()));
            fresh.insert("kind".to_owned(), toml::Value::Integer(3));
            fresh.insert("host".to_owned(), toml::Value::String(String::new()));
            fresh.insert("port".to_owned(), toml::Value::Integer(1080));
            fresh.insert("user".to_owned(), toml::Value::String(String::new()));
            fresh.insert(
                "prompt_for_password".to_owned(),
                toml::Value::Boolean(false),
            );
            profiles.push(toml::Value::Table(fresh));
        }
    });
}

/// The fields of one proxy profile. Returns whether it is to be removed.
fn proxy_fields(
    ui: &mut egui::Ui,
    profile: &mut toml::Table,
    passwords: &mut BTreeMap<String, String>,
    index: usize,
    i18n: &I18n,
) -> bool {
    let mut remove = false;
    let text = |ui: &mut egui::Ui, profile: &mut toml::Table, key: &str, label_key: &str| {
        let label = ui.label(i18n.t(label_key)).id;
        if let Some(toml::Value::String(value)) = profile.get_mut(key) {
            ui.add(egui::TextEdit::singleline(value).desired_width(240.0))
                .labelled_by(label);
        }
        ui.end_row();
    };
    text(ui, profile, "name", "prefs-proxy-name");

    let label = ui.label(i18n.t("prefs-proxy-type")).id;
    if let Some(toml::Value::Integer(kind)) = profile.get_mut("kind") {
        egui::ComboBox::from_id_salt(("preferences_proxy_kind", index))
            .selected_text(proxy_kind_name(*kind))
            .width(240.0)
            .show_ui(ui, |ui| {
                for (number, name) in (1i64..).zip(PROXY_KINDS) {
                    ui.selectable_value(kind, number, name);
                }
            })
            .response
            .labelled_by(label);
    }
    ui.end_row();

    text(ui, profile, "host", "sites-field-address");
    let label = ui.label(i18n.t("sites-field-port")).id;
    if let Some(toml::Value::Integer(port)) = profile.get_mut("port") {
        ui.add(egui::DragValue::new(port).range(1..=65_535))
            .labelled_by(label);
    }
    ui.end_row();
    text(ui, profile, "user", "sites-field-user");

    // The password is kept apart from the settings, by the profile's name.
    let name = profile
        .get("name")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let label = ui.label(i18n.t("sites-field-password")).id;
    let typed = passwords.entry(name).or_default();
    ui.add(
        egui::TextEdit::singleline(typed)
            .password(true)
            .hint_text(i18n.t("prefs-proxy-password-hint"))
            .desired_width(240.0),
    )
    .labelled_by(label);
    ui.end_row();

    if let Some(toml::Value::Boolean(ask)) = profile.get_mut("prompt_for_password") {
        ui.checkbox(ask, i18n.t("prefs-proxy-ask"));
    }
    if ui.button(i18n.t("action-delete")).clicked() {
        remove = true;
    }
    ui.end_row();
    remove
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

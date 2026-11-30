// SPDX-License-Identifier: GPL-3.0-or-later

//! The guide under Help: a few topics about how the program is used, then
//! every option of the preferences and of the sites with what it does, in
//! the order of the preferences.
//!
//! The options are not listed by hand: they are those the settings describe
//! (see `lightfxp_config::describe`), so an option that is added appears
//! here by itself, and a test fails until it has its explanation in every
//! language.

use eframe::egui::{self, RichText};
use lightfxp_config::{Settings, SiteOptions};

use crate::i18n::I18n;
use crate::ui::preferences::label_key;

/// The general topics, in the order they are listed.
pub const TOPICS: [&str; 7] = [
    "start",
    "transfers",
    "fxp",
    "queue",
    "tools",
    "security",
    "settings",
];

/// What the guide shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// A general topic, by its name among [`TOPICS`].
    Topic(String),
    /// The options of a section of the settings, by its name in the file.
    Section(String),
}

/// The guide, while it can be opened.
#[derive(Debug, Clone)]
pub struct HelpWindow {
    /// Whether it is on screen.
    pub open: bool,
    /// What is typed in its search box.
    pub search: String,
    /// The page shown while nothing is searched for.
    pub page: Page,
}

impl Default for HelpWindow {
    fn default() -> Self {
        Self {
            open: false,
            search: String::new(),
            page: Page::Topic("start".to_owned()),
        }
    }
}

/// The name of an option's explanation among the translations.
#[must_use]
pub fn help_key(section: &str, key: &str) -> String {
    format!("help-{section}-{key}")
}

/// The paragraphs of a topic: as many as the translations have.
fn paragraphs(i18n: &I18n, topic: &str) -> Vec<String> {
    (1..=20u32)
        .map(|number| format!("help-topic-{topic}-p{number}"))
        .take_while(|key| i18n.has(crate::Language::English, key))
        .map(|key| i18n.t(&key))
        .collect()
}

/// One option: what it is called, and what it does.
fn option(ui: &mut egui::Ui, i18n: &I18n, section: &str, key: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(i18n.t(&label_key(section, key))).strong());
    ui.label(i18n.t(&help_key(section, key)));
}

fn topic(ui: &mut egui::Ui, i18n: &I18n, name: &str) {
    ui.heading(i18n.t(&format!("help-topic-{name}")));
    for paragraph in paragraphs(i18n, name) {
        ui.add_space(6.0);
        ui.label(paragraph);
    }
}

fn section(ui: &mut egui::Ui, i18n: &I18n, id: &str) {
    let sections = Settings::sections();
    let Some(section) = sections.iter().find(|section| section.id == id) else {
        return;
    };
    ui.heading(i18n.t(&format!("prefs-section-{id}")));
    ui.add_space(4.0);
    ui.label(i18n.t(&format!("help-section-{id}")));
    if id == "site" {
        ui.add_space(4.0);
        ui.label(i18n.t("help-site-options-note"));
    }
    let mut group = "";
    for setting in &section.settings {
        // The options of a site come in groups, as in the Site Manager.
        if id == "site" {
            let of = SiteOptions::group_of(setting.key);
            if of != group {
                group = of;
                ui.add_space(10.0);
                ui.label(
                    RichText::new(i18n.t(&format!("prefs-group-{group}")))
                        .strong()
                        .size(15.0),
                );
                ui.separator();
            }
        }
        option(ui, i18n, id, setting.key);
    }
}

/// Everything that has `wanted` in its name or in its text.
fn found(ui: &mut egui::Ui, i18n: &I18n, wanted: &str) {
    let wanted = wanted.to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&wanted);
    let mut any = false;
    for name in TOPICS {
        let title = i18n.t(&format!("help-topic-{name}"));
        let matching: Vec<String> = paragraphs(i18n, name)
            .into_iter()
            .filter(|paragraph| has(paragraph) || has(&title))
            .collect();
        if !matching.is_empty() {
            any = true;
            ui.add_space(8.0);
            ui.label(RichText::new(title).strong().size(15.0));
            for paragraph in matching {
                ui.add_space(4.0);
                ui.label(paragraph);
            }
        }
    }
    for section in Settings::sections() {
        let matching: Vec<&str> = section
            .settings
            .iter()
            .map(|setting| setting.key)
            .filter(|key| {
                has(&i18n.t(&label_key(section.id, key)))
                    || has(&i18n.t(&help_key(section.id, key)))
            })
            .collect();
        if matching.is_empty() {
            continue;
        }
        any = true;
        ui.add_space(8.0);
        ui.label(
            RichText::new(i18n.t(&format!("prefs-section-{}", section.id)))
                .strong()
                .size(15.0),
        );
        ui.separator();
        for key in matching {
            option(ui, i18n, section.id, key);
        }
    }
    if !any {
        ui.weak(i18n.t("help-nothing-found"));
    }
}

/// Draws the guide if it is open.
pub fn show(ctx: &egui::Context, window: &mut HelpWindow, i18n: &I18n) {
    if !window.open {
        return;
    }
    let mut open = true;
    egui::Window::new(i18n.t("help-title"))
        .open(&mut open)
        .collapsible(false)
        .default_size([900.0, 580.0])
        .min_size([640.0, 380.0])
        .show(ctx, |ui| {
            egui::Panel::left("help_contents")
                .resizable(true)
                .default_size(220.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut window.search)
                            .hint_text(i18n.t("help-search"))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("help_contents_list")
                        .show(ui, |ui| {
                            let searching = !window.search.trim().is_empty();
                            ui.weak(i18n.t("help-topics"));
                            for name in TOPICS {
                                let page = Page::Topic(name.to_owned());
                                let selected = !searching && window.page == page;
                                let title = i18n.t(&format!("help-topic-{name}"));
                                if ui.selectable_label(selected, title).clicked() {
                                    window.page = page;
                                    window.search.clear();
                                }
                            }
                            ui.add_space(8.0);
                            ui.weak(i18n.t("help-options"));
                            for section in Settings::sections() {
                                let page = Page::Section(section.id.to_owned());
                                let selected = !searching && window.page == page;
                                let title = i18n.t(&format!("prefs-section-{}", section.id));
                                if ui.selectable_label(selected, title).clicked() {
                                    window.page = page;
                                    window.search.clear();
                                }
                            }
                        });
                });
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("help_page")
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let wanted = window.search.trim();
                        if wanted.is_empty() {
                            match &window.page {
                                Page::Topic(name) => topic(ui, i18n, name),
                                Page::Section(id) => section(ui, i18n, id),
                            }
                        } else {
                            found(ui, i18n, wanted);
                        }
                    });
            });
        });
    if !open {
        window.open = false;
    }
}

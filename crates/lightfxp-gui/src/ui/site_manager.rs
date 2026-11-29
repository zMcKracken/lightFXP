// SPDX-License-Identifier: GPL-3.0-or-later

//! The Site Manager window: the site tree on the left, the selected site's
//! options on the right, with a search box that filters options across all
//! sections.

use eframe::egui::{self, RichText};

use crate::i18n::I18n;
use crate::model::{
    ConnectionType, DataMode, ListCommand, LoginType, SiteProfile, SiteToSiteMethod,
};
use crate::theme::Palette;
use crate::ui::icons::{self, Icon};

/// A group of options of a site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    /// Name, address, login.
    General,
    /// Listing and data connection.
    Ftp,
    /// Encryption of listings and transfers.
    Tls,
    /// Site-to-site behaviour.
    Transfer,
}

impl Section {
    const ALL: [Self; 4] = [Self::General, Self::Ftp, Self::Tls, Self::Transfer];

    const fn title_key(self) -> &'static str {
        match self {
            Self::General => "sites-section-general",
            Self::Ftp => "sites-section-ftp",
            Self::Tls => "sites-section-tls",
            Self::Transfer => "sites-section-transfer",
        }
    }
}

/// State of the Site Manager window.
#[derive(Debug, Clone)]
pub struct SiteManager {
    /// Whether the window is shown.
    pub open: bool,
    /// All sites.
    pub sites: Vec<SiteProfile>,
    /// Index of the site being edited.
    pub selected: usize,
    /// Filter for the site tree.
    pub site_search: String,
    /// Filter for the options.
    pub option_search: String,
    /// Section shown when no option filter is active.
    pub section: Section,
}

impl SiteManager {
    /// A closed window over the given sites.
    #[must_use]
    pub fn new(sites: Vec<SiteProfile>) -> Self {
        Self {
            open: false,
            sites,
            selected: 0,
            site_search: String::new(),
            option_search: String::new(),
            section: Section::General,
        }
    }
}

/// Draws the window if it is open.
pub fn show(ctx: &egui::Context, state: &mut SiteManager, i18n: &I18n, palette: &Palette) {
    let mut open = state.open;
    egui::Window::new(i18n.t("sites-title"))
        .open(&mut open)
        .collapsible(false)
        .default_size([880.0, 540.0])
        .min_size([640.0, 380.0])
        .show(ctx, |ui| {
            egui::Panel::left("site_manager_tree")
                .resizable(true)
                .default_size(230.0)
                .show(ui, |ui| {
                    tree(ui, state, i18n, palette);
                });
            egui::CentralPanel::default().show(ui, |ui| {
                editor(ui, state, i18n, palette);
            });
        });
    state.open = open;
}

fn tree(ui: &mut egui::Ui, state: &mut SiteManager, i18n: &I18n, palette: &Palette) {
    ui.add(
        egui::TextEdit::singleline(&mut state.site_search)
            .hint_text(i18n.t("sites-search-hint"))
            .desired_width(f32::INFINITY),
    );
    ui.horizontal(|ui| {
        let tint = ui.visuals().text_color();
        let _ = icons::button(ui, Icon::Plus, &i18n.t("sites-new-site"), tint);
        let _ = icons::button(ui, Icon::Plus, &i18n.t("sites-new-group"), tint);
    });
    ui.separator();

    let filter = state.site_search.to_lowercase();
    let mut groups: Vec<&str> = state.sites.iter().map(|site| site.group.as_str()).collect();
    groups.dedup();
    let groups: Vec<String> = groups.into_iter().map(str::to_owned).collect();

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for group in &groups {
                egui::CollapsingHeader::new(RichText::new(group).strong())
                    .id_salt(("site_group", group))
                    .default_open(true)
                    .show(ui, |ui| {
                        for (index, site) in state.sites.iter().enumerate() {
                            if &site.group != group || !site.name.to_lowercase().contains(&filter) {
                                continue;
                            }
                            let (icon, tint) = match site.connection {
                                ConnectionType::Ftp => (Icon::Unlock, palette.insecure),
                                _ if site.legacy_tls => (Icon::Warning, palette.insecure),
                                _ => (Icon::Lock, palette.secure),
                            };
                            let clicked = ui
                                .horizontal(|ui| {
                                    icons::show(ui, icon, tint);
                                    ui.selectable_label(state.selected == index, &site.name)
                                        .clicked()
                                })
                                .inner;
                            if clicked {
                                state.selected = index;
                            }
                        }
                    });
            }
        });
}

fn editor(ui: &mut egui::Ui, state: &mut SiteManager, i18n: &I18n, palette: &Palette) {
    let Some(site) = state.sites.get_mut(state.selected) else {
        return;
    };

    ui.horizontal(|ui| {
        ui.heading(&site.name);
        ui.weak(&site.group);
    });
    if site.legacy_tls {
        ui.horizontal(|ui| {
            icons::show(ui, Icon::Warning, palette.insecure);
            ui.label(RichText::new(i18n.t("sites-legacy-warning")).color(palette.insecure));
        });
    }
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        for section in Section::ALL {
            ui.selectable_value(&mut state.section, section, i18n.t(section.title_key()));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.option_search)
                    .hint_text(i18n.t("sites-options-search-hint"))
                    .desired_width(220.0),
            );
            icons::show(ui, Icon::Search, ui.visuals().weak_text_color());
        });
    });
    ui.separator();

    let filter = state.option_search.trim().to_lowercase();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if filter.is_empty() {
                section(ui, state.section, site, i18n, &filter);
            } else {
                // A filter looks through every section at once.
                for candidate in Section::ALL {
                    ui.label(
                        RichText::new(i18n.t(candidate.title_key()))
                            .strong()
                            .color(palette.accent),
                    );
                    section(ui, candidate, site, i18n, &filter);
                    ui.add_space(8.0);
                }
            }
        });

    ui.separator();
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let _ = ui.button(i18n.t("action-close"));
        let _ = ui.button(i18n.t("action-save"));
        let _ = ui.button(RichText::new(i18n.t("action-connect")).strong());
    });
}

fn section(ui: &mut egui::Ui, section: Section, site: &mut SiteProfile, i18n: &I18n, filter: &str) {
    egui::Grid::new(("site_options", section.title_key()))
        .num_columns(2)
        .spacing([18.0, 9.0])
        .show(ui, |ui| {
            let mut fields = Fields { ui, i18n, filter };
            match section {
                Section::General => general(&mut fields, site),
                Section::Ftp => ftp(&mut fields, site),
                Section::Tls => tls(&mut fields, site),
                Section::Transfer => transfer(&mut fields, site),
            }
        });
}

/// Draws labelled option rows, hiding those that do not match the filter.
struct Fields<'a> {
    ui: &'a mut egui::Ui,
    i18n: &'a I18n,
    filter: &'a str,
}

impl Fields<'_> {
    /// One option: its label, then the widget, tied together for screen readers.
    fn row(&mut self, label_key: &str, widget: impl FnOnce(&mut egui::Ui) -> egui::Response) {
        let label = self.i18n.t(label_key);
        if !self.filter.is_empty() && !label.to_lowercase().contains(self.filter) {
            return;
        }
        let label_id = self.ui.label(label).id;
        widget(self.ui).labelled_by(label_id);
        self.ui.end_row();
    }

    fn text(&mut self, label_key: &str, value: &mut String) {
        self.row(label_key, |ui| {
            ui.add(egui::TextEdit::singleline(value).desired_width(320.0))
        });
    }

    fn toggle(&mut self, label_key: &str, value: &mut bool) {
        self.row(label_key, |ui| ui.checkbox(value, ""));
    }

    fn choice<T: PartialEq + Copy>(
        &mut self,
        label_key: &str,
        value: &mut T,
        options: &[(T, String)],
    ) {
        self.row(label_key, |ui| {
            let current = options
                .iter()
                .find(|(option, _)| option == value)
                .map(|(_, text)| text.clone());
            egui::ComboBox::from_id_salt(label_key)
                .width(320.0)
                .selected_text(current.unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (option, text) in options {
                        ui.selectable_value(value, *option, text);
                    }
                })
                .response
        });
    }
}

fn general(fields: &mut Fields<'_>, site: &mut SiteProfile) {
    let t = |key: &str| fields.i18n.t(key);
    let connections = [
        (ConnectionType::FtpExplicitTls, t("sites-conn-ftpes")),
        (
            ConnectionType::FtpImplicitTls,
            t("sites-conn-ftps-implicit"),
        ),
        (ConnectionType::Sftp, t("sites-conn-sftp")),
        (ConnectionType::Ftp, t("sites-conn-ftp")),
    ];
    let logins = [
        (LoginType::Normal, t("sites-login-normal")),
        (LoginType::Anonymous, t("sites-login-anonymous")),
        (LoginType::Prompt, t("sites-login-prompt")),
        (LoginType::Key, t("sites-login-key")),
    ];

    fields.text("sites-field-name", &mut site.name);
    fields.choice(
        "sites-field-connection-type",
        &mut site.connection,
        &connections,
    );
    fields.text("sites-field-address", &mut site.address);
    fields.row("sites-field-port", |ui| {
        ui.add(egui::TextEdit::singleline(&mut site.port).desired_width(70.0))
    });
    fields.choice("sites-field-login-type", &mut site.login, &logins);
    fields.text("sites-field-user", &mut site.user);
    fields.row("sites-field-password", |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut site.password)
                .password(true)
                .desired_width(320.0),
        )
    });
    fields.text("sites-field-remote-path", &mut site.remote_path);
    fields.text("sites-field-local-path", &mut site.local_path);
    fields.row("sites-field-notes", |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut site.notes)
                .desired_rows(2)
                .desired_width(320.0),
        )
    });
}

fn ftp(fields: &mut Fields<'_>, site: &mut SiteProfile) {
    let t = |key: &str| fields.i18n.t(key);
    let lists = [
        (ListCommand::Auto, t("sites-list-auto")),
        (ListCommand::List, "LIST".to_owned()),
        (ListCommand::Mlsd, "MLSD".to_owned()),
        (ListCommand::StatL, "STAT -l".to_owned()),
    ];
    let modes = [
        (DataMode::Global, t("sites-data-global")),
        (DataMode::Passive, t("sites-data-passive")),
        (DataMode::Active, t("sites-data-active")),
    ];
    fields.choice("sites-field-list-command", &mut site.list_command, &lists);
    fields.choice("sites-field-data-mode", &mut site.data_mode, &modes);
}

fn tls(fields: &mut Fields<'_>, site: &mut SiteProfile) {
    fields.toggle("sites-field-secure-listing", &mut site.secure_listing);
    fields.toggle("sites-field-secure-transfers", &mut site.secure_transfers);
    fields.toggle("sites-field-secure-fxp", &mut site.secure_site_to_site);
}

fn transfer(fields: &mut Fields<'_>, site: &mut SiteProfile) {
    let t = |key: &str| fields.i18n.t(key);
    let methods = [
        (SiteToSiteMethod::Direct, t("sites-fxp-direct")),
        (SiteToSiteMethod::Indirect, t("sites-fxp-indirect")),
    ];
    fields.choice("sites-field-fxp-method", &mut site.site_to_site, &methods);
    fields.toggle("sites-field-fxp-source-active", &mut site.fxp_source_active);
    fields.toggle(
        "sites-field-fxp-target-passive",
        &mut site.fxp_target_passive,
    );
}

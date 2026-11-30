// SPDX-License-Identifier: GPL-3.0-or-later

//! The Site Manager window: the tree of sites and groups on the left, the
//! selected one's options on the right, with a search box that filters
//! options across all sections.
//!
//! Options that can be set for everything, for a group or for a site show
//! the value they inherit as their first choice, the way FlashFXP's
//! "(Global)" entries do.

use eframe::egui::{self, RichText};
use lightfxp_config::choices::{
    BufferSize, ConnectionType, DataMode, ListCommand, ListParameters, LoginType, PassiveAddress,
    Pret, SiteToSiteMethod, TlsFloor,
};
use lightfxp_config::sites::parse_endpoint;
use lightfxp_config::{Kind, SiteBookError, SiteEntry, SiteOptions, SiteOverrides, resolve};

use crate::i18n::I18n;
use crate::profile::{Profile, VaultState};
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
    /// Timeouts, retries, local address.
    Connection,
    /// What only SFTP sites have.
    Sftp,
}

impl Section {
    /// Every section, in the order of the tabs.
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Ftp,
        Self::Tls,
        Self::Transfer,
        Self::Connection,
        Self::Sftp,
    ];

    /// The groups of per-site options shown in this section.
    const fn groups(self) -> &'static [&'static str] {
        match self {
            Self::General => &[],
            Self::Ftp => &["listing", "data", "glftpd"],
            Self::Tls => &["encryption"],
            Self::Transfer => &["transfer", "browsing"],
            Self::Connection => &["connection", "keep_alive"],
            Self::Sftp => &["sftp"],
        }
    }

    const fn title_key(self) -> &'static str {
        match self {
            Self::General => "sites-section-general",
            Self::Ftp => "sites-section-ftp",
            Self::Tls => "sites-section-tls",
            Self::Transfer => "sites-section-transfer",
            Self::Connection => "sites-section-connection",
            Self::Sftp => "sites-section-sftp",
        }
    }
}

/// What is selected in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Selection {
    /// Nothing.
    #[default]
    Nothing,
    /// The site with this identifier.
    Site(String),
    /// The group with this path.
    Group(Vec<String>),
}

/// A site being edited: a copy, written back when saved.
#[derive(Debug, Clone)]
pub struct Draft {
    /// The site as edited so far.
    pub entry: SiteEntry,
    /// The addresses, one per line.
    pub addresses: String,
    /// The port, as typed. Empty for the connection type's usual one.
    pub port: String,
    /// The password, as typed.
    pub password: String,
    /// Whether the site is not in the book yet.
    pub is_new: bool,
    saved: (SiteEntry, String, String, String),
}

impl Draft {
    fn of(entry: &SiteEntry, password: Option<String>, is_new: bool) -> Self {
        let addresses = entry.addresses.join("\n");
        let port = if entry.port == 0 {
            String::new()
        } else {
            entry.port.to_string()
        };
        let password = password.unwrap_or_default();
        Self {
            entry: entry.clone(),
            saved: (
                entry.clone(),
                addresses.clone(),
                port.clone(),
                password.clone(),
            ),
            addresses,
            port,
            password,
            is_new,
        }
    }

    /// Whether anything was changed since the site was opened or saved.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.is_new
            || self.saved.0 != self.entry
            || self.saved.1 != self.addresses
            || self.saved.2 != self.port
            || self.saved.3 != self.password
    }

    /// The site as it would be saved, or the message key of what is wrong.
    fn finish(&self) -> Result<SiteEntry, &'static str> {
        let mut entry = self.entry.clone();
        entry.name = entry.name.trim().to_owned();
        if entry.name.is_empty() {
            return Err("sites-error-name");
        }
        entry.port = match self.port.trim() {
            "" => 0,
            text => text
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or("sites-error-port")?,
        };
        entry.addresses = self
            .addresses
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        let readable = entry
            .addresses
            .iter()
            .all(|address| parse_endpoint(address, 21).is_some());
        if entry.addresses.is_empty() || !readable {
            return Err("sites-error-address");
        }
        if entry.start_at >= entry.addresses.len() {
            entry.start_at = 0;
        }
        Ok(entry)
    }
}

/// A group being edited.
#[derive(Debug, Clone)]
pub struct GroupDraft {
    /// Where the group is now.
    pub path: Vec<String>,
    /// Its name, as typed.
    pub name: String,
    /// The options it sets.
    pub options: SiteOverrides,
}

/// What the window asks the application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Connect to the site with this identifier.
    Connect(String),
    /// Ask for the master password, or offer to create the vault.
    OpenVault,
}

/// State of the Site Manager window.
#[derive(Debug, Clone)]
pub struct SiteManager {
    /// Whether the window is shown.
    pub open: bool,
    /// What is selected in the tree.
    pub selection: Selection,
    /// The site being edited.
    pub draft: Option<Draft>,
    /// The group being edited.
    pub group: Option<GroupDraft>,
    /// Filter for the site tree.
    pub site_search: String,
    /// Filter for the options.
    pub option_search: String,
    /// Section shown when no option filter is active.
    pub section: Section,
    /// The latest problem or confirmation, already translated.
    pub message: Option<String>,
    /// Where the user wants to go while the current site has unsaved changes.
    pub pending: Option<Selection>,
    confirm_delete: bool,
}

impl Default for SiteManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SiteManager {
    /// A closed window with nothing selected.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            open: false,
            selection: Selection::Nothing,
            draft: None,
            group: None,
            site_search: String::new(),
            option_search: String::new(),
            section: Section::General,
            message: None,
            pending: None,
            confirm_delete: false,
        }
    }

    /// Selects something in the tree and opens it for editing, discarding
    /// unsaved changes to what was selected before.
    pub fn select(&mut self, profile: &Profile, selection: Selection) {
        self.draft = None;
        self.group = None;
        self.pending = None;
        self.confirm_delete = false;
        self.message = None;
        match &selection {
            Selection::Nothing => {}
            Selection::Site(id) => {
                let Some(entry) = profile.book.site(id) else {
                    self.selection = Selection::Nothing;
                    return;
                };
                self.draft = Some(Draft::of(entry, profile.password_of(entry), false));
            }
            Selection::Group(path) => {
                self.group = Some(GroupDraft {
                    path: path.clone(),
                    name: path.last().cloned().unwrap_or_default(),
                    options: profile
                        .book
                        .group_options(path)
                        .cloned()
                        .unwrap_or_default(),
                });
            }
        }
        self.selection = selection;
    }

    /// Selects the first site, if nothing is selected: what the window shows
    /// when it opens.
    pub fn select_something(&mut self, profile: &Profile) {
        if self.selection != Selection::Nothing || self.draft.is_some() {
            return;
        }
        // FlashFXP "Remember last used site in Site Manager": the site
        // connected to last, if it is still there; the first one otherwise.
        let last = profile
            .settings
            .behaviour
            .remember_last_site
            .then_some(profile.remembered.last_site.as_str())
            .and_then(|id| profile.book.site(id));
        if let Some(site) = last.or_else(|| profile.book.sites.first()) {
            self.select(profile, Selection::Site(site.id.clone()));
        }
    }

    /// FlashFXP "New > Site": starts a site in the selected group. It joins
    /// the book when saved.
    pub fn new_site(&mut self, i18n: &I18n) {
        let group = match &self.selection {
            Selection::Group(path) => path.clone(),
            _ => self
                .draft
                .as_ref()
                .map_or_else(Vec::new, |draft| draft.entry.group.clone()),
        };
        let entry = SiteEntry {
            group,
            ..SiteEntry::named(&i18n.t("sites-new-site"))
        };
        self.selection = Selection::Site(entry.id.clone());
        self.draft = Some(Draft::of(&entry, None, true));
        self.group = None;
        self.section = Section::General;
        self.message = None;
        self.confirm_delete = false;
    }

    /// FlashFXP "New > Group": adds a group inside the selected one.
    pub fn new_group(&mut self, profile: &mut Profile, i18n: &I18n) {
        let mut path = match &self.selection {
            Selection::Group(path) => path.clone(),
            _ => Vec::new(),
        };
        let base = i18n.t("sites-new-group");
        let mut name = base.clone();
        let mut number = 2;
        loop {
            path.push(name);
            if !profile.book.has_group(&path) {
                break;
            }
            path.pop();
            name = format!("{base} ({number})");
            number += 1;
        }
        match profile.book.add_group(&path) {
            Ok(()) => {
                self.persist(profile, i18n);
                self.select(profile, Selection::Group(path));
            }
            Err(error) => self.message = Some(book_error(&error, i18n)),
        }
    }

    fn persist(&mut self, profile: &Profile, i18n: &I18n) -> bool {
        match profile.save_sites() {
            Ok(()) => true,
            Err(error) => {
                self.message = Some(storage_error(&error, i18n));
                false
            }
        }
    }

    /// Writes the site or group being edited to the book, the password to
    /// the vault, and both to disk. Returns whether it worked; the reason is
    /// in [`Self::message`] when it did not.
    pub fn save(&mut self, profile: &mut Profile, i18n: &I18n) -> bool {
        if self.group.is_some() {
            return self.save_group(profile, i18n);
        }
        let Some(draft) = &self.draft else {
            return true;
        };
        let entry = match draft.finish() {
            Ok(entry) => entry,
            Err(key) => {
                self.message = Some(i18n.t(key));
                return false;
            }
        };
        let stored = if draft.is_new {
            profile.book.add_site(entry.clone()).map(drop)
        } else {
            profile.book.update_site(entry.clone())
        };
        if let Err(error) = stored {
            self.message = Some(book_error(&error, i18n));
            return false;
        }
        let password = if entry.stores_password() {
            draft.password.as_str()
        } else {
            ""
        };
        if let Err(error) = profile.set_password(&entry, password) {
            self.message = Some(storage_error(&error, i18n));
            return false;
        }
        if !self.persist(profile, i18n) {
            return false;
        }
        self.select(profile, Selection::Site(entry.id));
        self.message = Some(i18n.t("sites-saved"));
        true
    }

    fn save_group(&mut self, profile: &mut Profile, i18n: &I18n) -> bool {
        let Some(group) = self.group.clone() else {
            return true;
        };
        let name = group.name.trim();
        let renamed = profile.book.rename_group(&group.path, name);
        if let Err(error) = renamed {
            self.message = Some(book_error(&error, i18n));
            return false;
        }
        let mut path = group.path.clone();
        if let Some(last) = path.last_mut() {
            name.clone_into(last);
        }
        if let Err(error) = profile.book.set_group_options(&path, group.options) {
            self.message = Some(book_error(&error, i18n));
            return false;
        }
        if !self.persist(profile, i18n) {
            return false;
        }
        self.select(profile, Selection::Group(path));
        self.message = Some(i18n.t("sites-saved"));
        true
    }

    /// FlashFXP "Delete": removes the selected site, or the selected group
    /// with everything inside, and their secrets.
    pub fn delete(&mut self, profile: &mut Profile, i18n: &I18n) {
        let removed = match &self.selection {
            Selection::Nothing => return,
            Selection::Site(id) => match profile.book.remove_site(id) {
                Ok(site) => vec![site],
                // A site that was never saved only has to be forgotten.
                Err(_) => Vec::new(),
            },
            Selection::Group(path) => profile.book.remove_group(path).unwrap_or_default(),
        };
        for site in &removed {
            if let Err(error) = profile.forget_secrets(site) {
                self.message = Some(storage_error(&error, i18n));
            }
        }
        self.persist(profile, i18n);
        let message = self.message.take();
        self.select(profile, Selection::Nothing);
        self.message = message;
    }

    /// FlashFXP "Copy": duplicates the selected site with its password.
    pub fn duplicate(&mut self, profile: &mut Profile, i18n: &I18n) {
        let Selection::Site(id) = &self.selection else {
            return;
        };
        let Ok(copy) = profile.book.duplicate_site(id) else {
            return;
        };
        if let (Some(from), Some(to)) = (profile.book.site(id), profile.book.site(&copy)) {
            let (from, to) = (from.clone(), to.clone());
            if let Err(error) = profile.copy_secrets(&from, &to) {
                self.message = Some(storage_error(&error, i18n));
            }
        }
        self.persist(profile, i18n);
        self.select(profile, Selection::Site(copy));
    }

    /// Goes to another entry of the tree. With unsaved changes, the
    /// preferences decide: ask first, or save without asking.
    pub fn go_to(&mut self, profile: &mut Profile, i18n: &I18n, target: Selection) {
        let dirty = self.draft.as_ref().is_some_and(Draft::is_dirty);
        if !dirty {
            self.select(profile, target);
        } else if profile.settings.confirmations.save_site_changes {
            self.pending = Some(target);
        } else if self.save(profile, i18n) {
            self.select(profile, target);
        }
    }
}

fn book_error(error: &SiteBookError, i18n: &I18n) -> String {
    match error {
        SiteBookError::EmptyName => i18n.t("sites-error-name"),
        SiteBookError::Duplicate(_) => i18n.t("sites-error-duplicate"),
        other => other.to_string(),
    }
}

fn storage_error(error: &dyn std::fmt::Display, i18n: &I18n) -> String {
    i18n.t_with(
        "sites-error-storage",
        &[("reason", error.to_string().into())],
    )
}

/// Draws the window if it is open and returns what it asks for.
pub fn show(
    ctx: &egui::Context,
    state: &mut SiteManager,
    profile: &mut Profile,
    i18n: &I18n,
    palette: &Palette,
) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    if !state.open {
        return outcomes;
    }
    state.select_something(profile);
    let mut open = true;
    let mut close = false;
    egui::Window::new(i18n.t("sites-title"))
        .open(&mut open)
        .collapsible(false)
        .default_size([900.0, 560.0])
        .min_size([680.0, 400.0])
        .show(ctx, |ui| {
            egui::Panel::left("site_manager_tree")
                .resizable(true)
                .default_size(240.0)
                .show(ui, |ui| {
                    tree(ui, state, profile, i18n, palette);
                });
            egui::CentralPanel::default().show(ui, |ui| {
                close = editor(ui, state, profile, i18n, palette, &mut outcomes);
            });
        });
    state.open = open && !close;
    outcomes
}

fn tree(
    ui: &mut egui::Ui,
    state: &mut SiteManager,
    profile: &mut Profile,
    i18n: &I18n,
    palette: &Palette,
) {
    ui.add(
        egui::TextEdit::singleline(&mut state.site_search)
            .hint_text(i18n.t("sites-search-hint"))
            .desired_width(f32::INFINITY),
    );
    let mut new_site = false;
    let mut new_group = false;
    ui.horizontal(|ui| {
        let tint = ui.visuals().text_color();
        new_site = icons::button(ui, Icon::Plus, &i18n.t("sites-new-site"), tint).clicked();
        new_group = icons::button(ui, Icon::Plus, &i18n.t("sites-new-group"), tint).clicked();
    });
    ui.separator();

    let mut clicked = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let filter = state.site_search.trim();
            if filter.is_empty() {
                let mut path = Vec::new();
                tree_level(ui, state, profile, palette, &mut path, &mut clicked);
            } else {
                // A search shows the matches as a flat list.
                for site in profile.book.search(filter) {
                    site_row(ui, state, site, palette, &mut clicked);
                }
            }
            if let Some(draft) = state.draft.as_ref().filter(|draft| draft.is_new) {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Plus, palette.accent);
                    let _ = ui.selectable_label(true, RichText::new(&draft.entry.name).italics());
                });
            }
        });

    if let Some(target) = clicked {
        state.go_to(profile, i18n, target);
    }
    if new_site {
        state.new_site(i18n);
    }
    if new_group {
        state.new_group(profile, i18n);
    }
}

fn tree_level(
    ui: &mut egui::Ui,
    state: &SiteManager,
    profile: &Profile,
    palette: &Palette,
    path: &mut Vec<String>,
    clicked: &mut Option<Selection>,
) {
    let groups: Vec<String> = profile
        .book
        .groups_in(path)
        .into_iter()
        .map(str::to_owned)
        .collect();
    for name in groups {
        path.push(name.clone());
        let selected = matches!(&state.selection, Selection::Group(current) if current == path);
        let title = if selected {
            RichText::new(&name).strong().color(palette.accent)
        } else {
            RichText::new(&name).strong()
        };
        let header = egui::CollapsingHeader::new(title)
            .id_salt(("site_group", path.clone()))
            .default_open(true)
            .show(ui, |ui| {
                tree_level(ui, state, profile, palette, path, clicked);
            });
        if header.header_response.clicked() {
            *clicked = Some(Selection::Group(path.clone()));
        }
        path.pop();
    }
    for site in profile.book.sites_in(path) {
        site_row(ui, state, site, palette, clicked);
    }
}

fn site_row(
    ui: &mut egui::Ui,
    state: &SiteManager,
    site: &SiteEntry,
    palette: &Palette,
    clicked: &mut Option<Selection>,
) {
    let (icon, tint) = if site.connection.is_encrypted() {
        (Icon::Lock, palette.secure)
    } else {
        (Icon::Unlock, palette.insecure)
    };
    let selected = matches!(&state.selection, Selection::Site(id) if *id == site.id);
    let name = if site.disabled {
        RichText::new(&site.name).weak()
    } else {
        RichText::new(&site.name)
    };
    ui.horizontal(|ui| {
        icons::show(ui, icon, tint);
        if ui.selectable_label(selected, name).clicked() {
            *clicked = Some(Selection::Site(site.id.clone()));
        }
    });
}

/// Draws the right-hand side. Returns whether the window should close.
#[expect(clippy::too_many_lines, reason = "one block per part of the editor")]
fn editor(
    ui: &mut egui::Ui,
    state: &mut SiteManager,
    profile: &mut Profile,
    i18n: &I18n,
    palette: &Palette,
    outcomes: &mut Vec<Outcome>,
) -> bool {
    let mut close = false;

    // Buttons first, at the bottom, so the scrolling area takes what is left.
    let mut save = false;
    let mut connect = false;
    let mut delete = false;
    let mut duplicate = false;
    let has_site = state.draft.is_some();
    let has_any = has_site || state.group.is_some();
    egui::Panel::bottom("site_manager_buttons")
        .frame(egui::Frame::NONE)
        .show(ui, |ui| {
            ui.separator();
            if let Some(target) = state.pending.clone() {
                let name = state
                    .draft
                    .as_ref()
                    .map_or_else(String::new, |draft| draft.entry.name.clone());
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Warning, palette.insecure);
                    ui.label(i18n.t_with("sites-unsaved", &[("name", name.into())]));
                    if ui.button(i18n.t("action-save")).clicked() && state.save(profile, i18n) {
                        state.select(profile, target.clone());
                    }
                    if ui.button(i18n.t("action-discard")).clicked() {
                        state.select(profile, target);
                    }
                    if ui.button(i18n.t("action-cancel")).clicked() {
                        state.pending = None;
                    }
                });
            }
            if let Some(message) = &state.message {
                ui.label(RichText::new(message).color(palette.accent));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close = ui.button(i18n.t("action-close")).clicked();
                ui.add_enabled_ui(has_any, |ui| {
                    save = ui.button(i18n.t("action-save")).clicked();
                });
                ui.add_enabled_ui(has_site, |ui| {
                    connect = ui
                        .button(RichText::new(i18n.t("action-connect")).strong())
                        .clicked();
                });
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(has_any, |ui| {
                        let key = if state.confirm_delete {
                            "sites-delete-confirm"
                        } else {
                            "sites-delete"
                        };
                        delete = ui.button(i18n.t(key)).clicked();
                    });
                    ui.add_enabled_ui(has_site, |ui| {
                        duplicate = ui.button(i18n.t("sites-duplicate")).clicked();
                    });
                });
            });
        });

    if !has_any {
        ui.centered_and_justified(|ui| {
            ui.weak(i18n.t("sites-none-selected"));
        });
        return close;
    }

    // What the site or group would get from above, without its own choices.
    let inherited = {
        let book = &profile.book;
        let path: &[String] = match (&state.draft, &state.group) {
            (Some(draft), _) => &draft.entry.group,
            (None, Some(group)) => group.path.split_last().map_or(&[], |(_, parent)| parent),
            (None, None) => &[],
        };
        let groups = (1..=path.len())
            .filter_map(|depth| path.get(..depth))
            .filter_map(|path| book.group_options(path));
        resolve(&profile.settings.site, groups, &SiteOverrides::default())
    };

    if let Some(draft) = &state.draft {
        ui.horizontal(|ui| {
            ui.heading(&draft.entry.name);
            ui.weak(draft.entry.group.join(" / "));
        });
        let options = {
            let mut options = inherited.clone();
            draft.entry.options.apply_to(&mut options);
            options
        };
        if draft.entry.connection.is_encrypted() && options.needs_legacy_tls() {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Warning, palette.insecure);
                ui.label(RichText::new(i18n.t("sites-legacy-warning")).color(palette.insecure));
            });
        }
    } else if let Some(group) = &state.group {
        ui.horizontal(|ui| {
            ui.heading(&group.name);
            ui.weak(i18n.t("sites-group-note"));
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
                    .desired_width(200.0),
            );
            icons::show(ui, Icon::Search, ui.visuals().weak_text_color());
        });
    });
    ui.separator();

    let filter = state.option_search.trim().to_lowercase();
    let vault_open = profile.vault_is_open();
    let vault_exists = !matches!(profile.vault, VaultState::Absent);
    // FlashFXP "Security: Reveal password when selecting password field".
    let vault = (
        vault_open,
        vault_exists,
        profile.settings.behaviour.reveal_password,
    );
    let mut open_vault = false;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let sections = if filter.is_empty() {
                vec![state.section]
            } else {
                // A filter looks through every section at once.
                Section::ALL.to_vec()
            };
            for section in sections {
                if !filter.is_empty() {
                    // A section with nothing that matches is left out whole.
                    let mut probe = Fields {
                        ui,
                        i18n,
                        filter: &filter,
                        matched: Some(0),
                    };
                    section_rows(&mut probe, section, state, &inherited, vault);
                    if probe.matched == Some(0) {
                        continue;
                    }
                    ui.label(
                        RichText::new(i18n.t(section.title_key()))
                            .strong()
                            .color(palette.accent),
                    );
                }
                egui::Grid::new(("site_options", section.title_key()))
                    .num_columns(2)
                    .spacing([18.0, 9.0])
                    .show(ui, |ui| {
                        let mut fields = Fields {
                            ui,
                            i18n,
                            filter: &filter,
                            matched: None,
                        };
                        open_vault |= section_rows(&mut fields, section, state, &inherited, vault);
                    });
                if !filter.is_empty() {
                    ui.add_space(8.0);
                }
            }
        });

    if open_vault {
        outcomes.push(Outcome::OpenVault);
    }
    if save || connect {
        // Connecting uses what is on screen, so it is saved first.
        let saved = state.save(profile, i18n);
        if saved
            && connect
            && let Selection::Site(id) = &state.selection
        {
            outcomes.push(Outcome::Connect(id.clone()));
            close = true;
        }
    }
    if delete {
        if state.confirm_delete || !profile.settings.confirmations.delete {
            state.delete(profile, i18n);
        } else {
            state.confirm_delete = true;
        }
    } else if save || connect || duplicate {
        state.confirm_delete = false;
    }
    if duplicate {
        state.duplicate(profile, i18n);
    }
    close
}

/// Draws labelled option rows, hiding those that do not match the filter.
struct Fields<'a> {
    ui: &'a mut egui::Ui,
    i18n: &'a I18n,
    filter: &'a str,
    /// When present, nothing is drawn: the rows that would be are counted.
    matched: Option<usize>,
}

/// The rows of one section, for the site or the group being edited.
/// Returns whether the vault was asked for.
fn section_rows(
    fields: &mut Fields<'_>,
    section: Section,
    state: &mut SiteManager,
    inherited: &SiteOptions,
    vault: (bool, bool, bool),
) -> bool {
    if let Some(draft) = &mut state.draft {
        match section {
            Section::General => return general(fields, draft, vault),
            Section::Tls => {
                if draft.entry.connection == ConnectionType::Sftp {
                    host_keys(fields, &mut draft.entry);
                } else {
                    certificates(fields, &mut draft.entry);
                }
                options(fields, section, &mut draft.entry.options, inherited);
            }
            _ => options(fields, section, &mut draft.entry.options, inherited),
        }
    } else if let Some(group) = &mut state.group {
        if section == Section::General {
            fields.text("sites-group-rename", &mut group.name);
        } else {
            options(fields, section, &mut group.options, inherited);
        }
    }
    false
}

impl Fields<'_> {
    /// One option: its label, then the widget, tied together for screen readers.
    fn row(&mut self, label_key: &str, widget: impl FnOnce(&mut egui::Ui, egui::Id)) {
        let label = self.i18n.t(label_key);
        if !self.filter.is_empty() && !label.to_lowercase().contains(self.filter) {
            return;
        }
        if let Some(matched) = &mut self.matched {
            *matched += 1;
            return;
        }
        let label_id = self.ui.label(label).id;
        widget(self.ui, label_id);
        self.ui.end_row();
    }

    fn text(&mut self, label_key: &str, value: &mut String) {
        self.row(label_key, |ui, label| {
            ui.add(egui::TextEdit::singleline(value).desired_width(320.0))
                .labelled_by(label);
        });
    }

    fn choice<T: PartialEq + Clone>(
        &mut self,
        label_key: &str,
        value: &mut T,
        options: &[(T, String)],
    ) {
        self.row(label_key, |ui, label| {
            let current = options
                .iter()
                .find(|(option, _)| option == value)
                .map(|(_, text)| text.clone());
            egui::ComboBox::from_id_salt(label_key)
                .width(320.0)
                .selected_text(current.unwrap_or_default())
                .show_ui(ui, |ui| {
                    for (option, text) in options {
                        ui.selectable_value(value, option.clone(), text);
                    }
                })
                .response
                .labelled_by(label);
        });
    }

    /// An option that can be left to what the group or the preferences say:
    /// the first choice is the inherited value, the others set one here.
    fn inherit_choice<T: PartialEq + Clone>(
        &mut self,
        label_key: &str,
        value: &mut Option<T>,
        inherited: &T,
        options: &[(T, String)],
    ) {
        let text_of = |wanted: &T| {
            options
                .iter()
                .find(|(option, _)| option == wanted)
                .map_or_else(String::new, |(_, text)| text.clone())
        };
        let global = self
            .i18n
            .t_with("sites-global", &[("value", text_of(inherited).into())]);
        self.row(label_key, |ui, label| {
            let current = value.as_ref().map_or_else(|| global.clone(), text_of);
            egui::ComboBox::from_id_salt(label_key)
                .width(320.0)
                .selected_text(current)
                .show_ui(ui, |ui| {
                    ui.selectable_value(value, None, &global);
                    for (option, text) in options {
                        ui.selectable_value(value, Some(option.clone()), text);
                    }
                })
                .response
                .labelled_by(label);
        });
    }

    fn inherit_toggle(&mut self, label_key: &str, value: &mut Option<bool>, inherited: bool) {
        let options = [
            (true, self.i18n.t("choice-yes")),
            (false, self.i18n.t("choice-no")),
        ];
        self.inherit_choice(label_key, value, &inherited, &options);
    }

    /// A number or text that is either inherited or set here: a "Custom"
    /// switch, then the value, which shows the inherited one while off.
    fn inherit_value<T: Clone>(
        &mut self,
        label_key: &str,
        value: &mut Option<T>,
        inherited: &T,
        widget: impl FnOnce(&mut egui::Ui, &mut T) -> egui::Response,
    ) {
        let custom = self.i18n.t("sites-custom");
        self.row(label_key, |ui, label| {
            ui.horizontal(|ui| {
                let mut on = value.is_some();
                if ui.checkbox(&mut on, custom).labelled_by(label).changed() {
                    *value = on.then(|| inherited.clone());
                }
                if let Some(own) = value {
                    widget(ui, own).labelled_by(label);
                } else {
                    let mut shown = inherited.clone();
                    ui.add_enabled_ui(false, |ui| widget(ui, &mut shown))
                        .inner
                        .labelled_by(label);
                }
            });
        });
    }

    fn inherit_number(
        &mut self,
        label_key: &str,
        value: &mut Option<u32>,
        inherited: u32,
        range: std::ops::RangeInclusive<u32>,
    ) {
        self.inherit_value(label_key, value, &inherited, |ui, number| {
            ui.add(egui::DragValue::new(number).range(range))
        });
    }

    fn inherit_text(&mut self, label_key: &str, value: &mut Option<String>, inherited: &str) {
        self.inherit_value(label_key, value, &inherited.to_owned(), |ui, text| {
            ui.add(egui::TextEdit::singleline(text).desired_width(230.0))
        });
    }
}

/// The "General" section of a site. Returns whether the vault was asked for.
fn general(
    fields: &mut Fields<'_>,
    draft: &mut Draft,
    (vault_open, vault_exists, reveal): (bool, bool, bool),
) -> bool {
    let t = |key: &str| fields.i18n.t(key);
    let connections = [
        (ConnectionType::FtpExplicitTls, t("sites-conn-ftpes")),
        (ConnectionType::FtpExplicitSsl, t("sites-conn-ftpes-ssl")),
        (ConnectionType::FtpImplicit, t("sites-conn-ftps-implicit")),
        (ConnectionType::Sftp, t("sites-conn-sftp")),
        (ConnectionType::Ftp, t("sites-conn-ftp")),
    ];
    let logins = [
        (LoginType::Normal, t("sites-login-normal")),
        (LoginType::Anonymous, t("sites-login-anonymous")),
        (LoginType::Prompt, t("sites-login-prompt")),
        (LoginType::Key, t("sites-login-key")),
        (LoginType::Agent, t("sites-login-agent")),
    ];
    let addresses_hint = t("sites-field-addresses-hint");
    let port_hint = draft.entry.connection.default_port().to_string();
    let vault_hint = t(if vault_exists {
        "sites-password-locked"
    } else {
        "sites-password-no-vault"
    });
    let mut open_vault = false;

    fields.text("sites-field-name", &mut draft.entry.name);
    fields.choice(
        "sites-field-connection-type",
        &mut draft.entry.connection,
        &connections,
    );
    fields.row("sites-field-address", |ui, label| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.addresses)
                .hint_text(addresses_hint)
                .desired_rows(1)
                .desired_width(320.0),
        )
        .labelled_by(label);
    });
    fields.row("sites-field-port", |ui, label| {
        ui.add(
            egui::TextEdit::singleline(&mut draft.port)
                .hint_text(port_hint)
                .desired_width(70.0),
        )
        .labelled_by(label);
    });
    fields.choice("sites-field-login-type", &mut draft.entry.login, &logins);
    if draft.entry.login != LoginType::Anonymous {
        fields.text("sites-field-user", &mut draft.entry.user);
    }
    // FlashFXP "Private Key": the name of a key in the key manager. Until
    // there is one, the path of a key file does as well.
    if draft.entry.login == LoginType::Key {
        fields.text("sites-field-private-key", &mut draft.entry.private_key);
    }
    if draft.entry.stores_password() {
        fields.row("sites-field-password", |ui, label| {
            if vault_open {
                // Dots, unless the preferences say to show the password
                // while it is being typed or looked at.
                let id = ui.make_persistent_id("site-password");
                let shown = reveal && ui.memory(|memory| memory.has_focus(id));
                ui.add(
                    egui::TextEdit::singleline(&mut draft.password)
                        .id(id)
                        .password(!shown)
                        .desired_width(320.0),
                )
                .labelled_by(label);
            } else {
                open_vault = ui.button(vault_hint).labelled_by(label).clicked();
            }
        });
    }
    fields.text("sites-field-account", &mut draft.entry.account);
    fields.text("sites-field-remote-path", &mut draft.entry.remote_path);
    fields.text("sites-field-local-path", &mut draft.entry.local_path);
    fields.row("sites-field-notes", |ui, label| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.entry.notes)
                .desired_rows(2)
                .desired_width(320.0),
        )
        .labelled_by(label);
    });
    open_vault
}

/// FlashFXP "Server Certificate": how many are accepted, and "Reset".
fn certificates(fields: &mut Fields<'_>, entry: &mut SiteEntry) {
    let count = entry.trusted_certificates.len();
    let text = fields
        .i18n
        .t_with("sites-certificates-count", &[("count", count.into())]);
    let reset = fields.i18n.t("sites-certificates-reset");
    fields.row("sites-field-certificates", |ui, label| {
        ui.horizontal(|ui| {
            ui.label(text);
            ui.add_enabled_ui(count > 0, |ui| {
                if ui.button(reset).labelled_by(label).clicked() {
                    entry.trusted_certificates.clear();
                }
            });
        });
    });
}

/// The SSH host keys accepted for an SFTP site, and "Forget": the only way
/// to connect again to a site whose key changed.
fn host_keys(fields: &mut Fields<'_>, entry: &mut SiteEntry) {
    let count = entry.trusted_host_keys.len();
    let text = fields
        .i18n
        .t_with("sites-certificates-count", &[("count", count.into())]);
    let reset = fields.i18n.t("sites-certificates-reset");
    fields.row("sites-field-host-keys", |ui, label| {
        ui.horizontal(|ui| {
            ui.label(text);
            ui.add_enabled_ui(count > 0, |ui| {
                if ui.button(reset).labelled_by(label).clicked() {
                    entry.trusted_host_keys.clear();
                }
            });
        });
    });
}

/// The inheritable options of a section, for a site or for a group.
fn options(
    fields: &mut Fields<'_>,
    section: Section,
    own: &mut SiteOverrides,
    inherited: &SiteOptions,
) {
    match section {
        Section::General | Section::Sftp => {}
        Section::Ftp => ftp_options(fields, own, inherited),
        Section::Tls => tls_options(fields, own, inherited),
        Section::Transfer => transfer_options(fields, own, inherited),
        Section::Connection => connection_options(fields, own, inherited),
    }
    remaining_options(fields, section.groups(), own, inherited);
}

/// The per-site options that have a row written for them above; every
/// other one is drawn from its description by [`remaining_options`].
pub const WRITTEN_OUT: [&str; 22] = [
    "list_command",
    "list_parameters",
    "data_mode",
    "passive_address",
    "resume_uploads_with_appe",
    "use_feat",
    "pret",
    "secure_listing",
    "secure_transfers",
    "secure_site_to_site",
    "allow_clear_site_to_site",
    "check_data_certificate",
    "tls_minimum_version",
    "site_to_site_method",
    "source_uses_active_mode",
    "target_uses_passive_mode",
    "connect_timeout_seconds",
    "retry_delay_seconds",
    "retry_count",
    "bind_address",
    "send_buffer",
    "receive_buffer",
];

/// Lines of text as one text, one per line.
fn lines_of(value: &toml::Value) -> String {
    value.as_array().map_or_default(|items| {
        items
            .iter()
            .filter_map(toml::Value::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// A value with a structure of its own as the file would hold it.
fn as_text(value: &toml::Value) -> String {
    let mut wrapper = toml::Table::new();
    wrapper.insert("value".to_owned(), value.clone());
    toml::to_string(&wrapper).unwrap_or_default()
}

/// A multi-line box whose text survives from one frame to the next while
/// it is being typed in, even when what is typed cannot be read yet.
fn typed_box(ui: &mut egui::Ui, salt: &str, text: &mut String, code: bool) -> egui::Response {
    let id = ui.make_persistent_id(("site_option_text", salt));
    if let Some(kept) = ui.data_mut(|data| data.get_temp::<String>(id)) {
        *text = kept;
    }
    let mut edit = egui::TextEdit::multiline(text)
        .desired_width(300.0)
        .desired_rows(3);
    if code {
        edit = edit.code_editor();
    }
    let response = ui.add(edit);
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, text.clone()));
    } else {
        ui.data_mut(|data| data.remove::<String>(id));
    }
    response
}

/// Every option of these groups that has no row of its own: drawn from
/// what the configuration says about it, so that none is out of reach.
#[expect(clippy::too_many_lines, reason = "one arm per kind of setting")]
fn remaining_options(
    fields: &mut Fields<'_>,
    groups: &[&str],
    own: &mut SiteOverrides,
    inherited: &SiteOptions,
) {
    use serde::Deserialize as _;
    let (Ok(toml::Value::Table(mut table)), Ok(toml::Value::Table(global))) = (
        toml::Value::try_from(&*own),
        toml::Value::try_from(inherited),
    ) else {
        return;
    };
    let before = table.clone();
    for setting in SiteOptions::described() {
        let key = setting.key;
        if WRITTEN_OUT.contains(&key) || !groups.contains(&SiteOptions::group_of(key)) {
            continue;
        }
        let Some(global_value) = global.get(key) else {
            continue;
        };
        let label = format!("opt-site-{key}");
        match &setting.kind {
            Kind::Toggle => {
                let mut value = table.get(key).and_then(toml::Value::as_bool);
                fields.inherit_toggle(&label, &mut value, global_value.as_bool().unwrap_or(false));
                set_or_clear(&mut table, key, value.map(toml::Value::Boolean));
            }
            Kind::Choice(names) => {
                let alternatives: Vec<(String, String)> = names
                    .iter()
                    .map(|name| {
                        let text =
                            crate::ui::preferences::choice_label(fields.i18n, "site", key, name);
                        (name.clone(), text)
                    })
                    .collect();
                let mut value = table
                    .get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned);
                let global_name = global_value.as_str().unwrap_or_default().to_owned();
                fields.inherit_choice(&label, &mut value, &global_name, &alternatives);
                set_or_clear(&mut table, key, value.map(toml::Value::String));
            }
            Kind::Number { max } => {
                let most = i64::try_from(*max).unwrap_or(i64::MAX);
                let mut value = table.get(key).and_then(toml::Value::as_integer);
                let global_number = global_value.as_integer().unwrap_or(0);
                fields.inherit_value(&label, &mut value, &global_number, |ui, number| {
                    ui.add(egui::DragValue::new(number).range(0..=most))
                });
                set_or_clear(&mut table, key, value.map(toml::Value::Integer));
            }
            Kind::Text => {
                let mut value = table
                    .get(key)
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned);
                fields.inherit_text(
                    &label,
                    &mut value,
                    global_value.as_str().unwrap_or_default(),
                );
                set_or_clear(&mut table, key, value.map(toml::Value::String));
            }
            Kind::List => {
                let mut value = table.get(key).map(lines_of);
                fields.inherit_value(&label, &mut value, &lines_of(global_value), |ui, text| {
                    typed_box(ui, key, text, false)
                });
                let lines = value.map(|text| {
                    toml::Value::Array(
                        text.lines()
                            .map(str::trim)
                            .filter(|line| !line.is_empty())
                            .map(|line| toml::Value::String(line.to_owned()))
                            .collect(),
                    )
                });
                set_or_clear(&mut table, key, lines);
            }
            Kind::Other => {
                let mut value = table.get(key).map(as_text);
                fields.inherit_value(&label, &mut value, &as_text(global_value), |ui, text| {
                    typed_box(ui, key, text, true)
                });
                match value {
                    None => {
                        table.remove(key);
                    }
                    // Text that cannot be read yet changes nothing.
                    Some(text) => {
                        let read = toml::from_str::<toml::Table>(&text)
                            .ok()
                            .and_then(|mut wrapper| wrapper.remove("value"));
                        if let Some(read) = read {
                            table.insert(key.to_owned(), read);
                        }
                    }
                }
            }
        }
    }
    // A change that would not be a valid set of options is dropped.
    if table != before
        && let Ok(changed) = SiteOverrides::deserialize(toml::Value::Table(table))
    {
        *own = changed;
    }
}

fn set_or_clear(table: &mut toml::Table, key: &str, value: Option<toml::Value>) {
    match value {
        Some(value) => {
            table.insert(key.to_owned(), value);
        }
        None => {
            table.remove(key);
        }
    }
}

/// Listing and data connection.
fn ftp_options(fields: &mut Fields<'_>, own: &mut SiteOverrides, inherited: &SiteOptions) {
    let t = |key: &str| fields.i18n.t(key);
    let lists = [
        (ListCommand::Auto, t("sites-list-auto")),
        (ListCommand::List, "LIST".to_owned()),
        (ListCommand::Mlsd, "MLSD".to_owned()),
        (ListCommand::StatL, "STAT -l".to_owned()),
    ];
    let modes = [
        (DataMode::Passive, t("sites-data-passive")),
        (DataMode::Active, t("sites-data-active")),
    ];
    let passive = [
        (PassiveAddress::Auto, t("sites-passive-auto")),
        (PassiveAddress::SiteAddress, t("sites-passive-site")),
        (PassiveAddress::Announced, t("sites-passive-announced")),
    ];
    let pret = [
        (Pret::Auto, t("sites-pret-auto")),
        (Pret::Always, t("sites-pret-always")),
        (Pret::Never, t("sites-pret-never")),
    ];
    // "Custom" keeps whatever was typed; the text box below edits it.
    let typed = match (&own.list_parameters, &inherited.list_parameters) {
        (Some(ListParameters::Custom(text)), _) | (None, ListParameters::Custom(text)) => {
            text.clone()
        }
        _ => String::new(),
    };
    let parameters = [
        (ListParameters::Default, t("sites-list-params-default")),
        (ListParameters::ShowHidden, t("sites-list-params-hidden")),
        (ListParameters::Custom(typed), t("sites-list-params-custom")),
    ];
    fields.inherit_choice(
        "sites-field-list-command",
        &mut own.list_command,
        &inherited.list_command,
        &lists,
    );
    fields.inherit_choice(
        "sites-field-list-parameters",
        &mut own.list_parameters,
        &inherited.list_parameters,
        &parameters,
    );
    if let Some(ListParameters::Custom(text)) = &mut own.list_parameters {
        fields.text("sites-list-params-custom", text);
    }
    fields.inherit_choice(
        "sites-field-data-mode",
        &mut own.data_mode,
        &inherited.data_mode,
        &modes,
    );
    fields.inherit_choice(
        "sites-field-passive-address",
        &mut own.passive_address,
        &inherited.passive_address,
        &passive,
    );
    fields.inherit_toggle(
        "sites-field-appe",
        &mut own.resume_uploads_with_appe,
        inherited.resume_uploads_with_appe,
    );
    fields.inherit_toggle(
        "sites-field-use-feat",
        &mut own.use_feat,
        inherited.use_feat,
    );
    fields.inherit_choice("sites-field-pret", &mut own.pret, &inherited.pret, &pret);
}

/// Encryption of listings and transfers.
fn tls_options(fields: &mut Fields<'_>, own: &mut SiteOverrides, inherited: &SiteOptions) {
    let floors = [
        (TlsFloor::Tls13, "TLS 1.3".to_owned()),
        (TlsFloor::Tls12, "TLS 1.2".to_owned()),
        (TlsFloor::Tls11, "TLS 1.1".to_owned()),
        (TlsFloor::Tls10, "TLS 1.0".to_owned()),
    ];
    fields.inherit_toggle(
        "sites-field-secure-listing",
        &mut own.secure_listing,
        inherited.secure_listing,
    );
    fields.inherit_toggle(
        "sites-field-secure-transfers",
        &mut own.secure_transfers,
        inherited.secure_transfers,
    );
    fields.inherit_toggle(
        "sites-field-secure-fxp",
        &mut own.secure_site_to_site,
        inherited.secure_site_to_site,
    );
    fields.inherit_toggle(
        "sites-field-allow-clear-fxp",
        &mut own.allow_clear_site_to_site,
        inherited.allow_clear_site_to_site,
    );
    fields.inherit_toggle(
        "sites-field-check-data-cert",
        &mut own.check_data_certificate,
        inherited.check_data_certificate,
    );
    fields.inherit_choice(
        "sites-field-tls-min",
        &mut own.tls_minimum_version,
        &inherited.tls_minimum_version,
        &floors,
    );
}

/// Site-to-site behaviour.
fn transfer_options(fields: &mut Fields<'_>, own: &mut SiteOverrides, inherited: &SiteOptions) {
    let t = |key: &str| fields.i18n.t(key);
    let methods = [
        (SiteToSiteMethod::Direct, t("sites-fxp-direct")),
        (SiteToSiteMethod::Indirect, t("sites-fxp-indirect")),
    ];
    fields.inherit_choice(
        "sites-field-fxp-method",
        &mut own.site_to_site_method,
        &inherited.site_to_site_method,
        &methods,
    );
    fields.inherit_toggle(
        "sites-field-fxp-source-active",
        &mut own.source_uses_active_mode,
        inherited.source_uses_active_mode,
    );
    fields.inherit_toggle(
        "sites-field-fxp-target-passive",
        &mut own.target_uses_passive_mode,
        inherited.target_uses_passive_mode,
    );
}

/// Timeouts, retries, local address.
fn connection_options(fields: &mut Fields<'_>, own: &mut SiteOverrides, inherited: &SiteOptions) {
    fields.inherit_number(
        "sites-field-connect-timeout",
        &mut own.connect_timeout_seconds,
        inherited.connect_timeout_seconds,
        1..=600,
    );
    fields.inherit_number(
        "sites-field-retry-delay",
        &mut own.retry_delay_seconds,
        inherited.retry_delay_seconds,
        0..=3600,
    );
    fields.inherit_number(
        "sites-field-retry-count",
        &mut own.retry_count,
        inherited.retry_count,
        0..=999,
    );
    fields.inherit_text(
        "sites-field-bind-address",
        &mut own.bind_address,
        &inherited.bind_address,
    );
    // FlashFXP "TCP/IP Buffer Size": (Global), Auto, or 4 KB to 1024 KB.
    let mut sizes = vec![
        (BufferSize::Default, fields.i18n.t("choice-system")),
        (BufferSize::Auto, fields.i18n.t("choice-auto")),
    ];
    sizes.extend(
        [4, 8, 16, 32, 64, 128, 256, 512, 1024]
            .map(|kilobytes| (BufferSize::Kilobytes(kilobytes), format!("{kilobytes} KB"))),
    );
    fields.inherit_choice(
        "opt-site-send_buffer",
        &mut own.send_buffer,
        &inherited.send_buffer,
        &sizes,
    );
    fields.inherit_choice(
        "opt-site-receive_buffer",
        &mut own.receive_buffer,
        &inherited.receive_buffer,
        &sizes,
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The main window: menu, toolbar, two file panes, queue, log, status bar.

use std::collections::BTreeSet;

use eframe::egui::{self, Align, Layout, RichText};
use lightfxp_config::Site;
use lightfxp_engine::service::{
    Event, LogKind as EngineLogKind, PaneId, PaneSecurity, Request, TransferKind,
};
use lightfxp_net::{Fingerprint, TrustPolicy};

use crate::i18n::{I18n, Language};
use crate::live::{self, Live};
use crate::model::{
    FileKind, LogKind, LogLine, LogSide, Pane, QueueItem, QueueKind, QueueState, Security,
    TransferMode,
};
use crate::theme::{self, Theme};
use crate::ui::file_pane::PaneAction;
use crate::ui::icons::{self, Icon};
use crate::ui::site_manager::SiteManager;
use crate::ui::{file_pane, log, queue, site_manager};
use crate::{demo, format};

/// The log keeps this many lines; older ones are dropped.
const LOG_LIMIT: usize = 5000;

/// A certificate the user is being asked about.
struct CertificatePrompt {
    pane: PaneId,
    site: Site,
    fingerprint: Fingerprint,
    reason: String,
}

/// The application state shown by the main window.
pub struct App {
    /// Translations and the current language.
    pub i18n: I18n,
    /// Dark or light.
    pub theme: Theme,
    /// Left file pane.
    pub left: Pane,
    /// Right file pane.
    pub right: Pane,
    /// Transfer queue.
    pub queue: Vec<QueueItem>,
    /// Status log.
    pub log: Vec<LogLine>,
    /// Contents of the quick-connect box.
    pub quick_connect: String,
    /// Contents of the password box next to it.
    pub password: String,
    /// Session transfer mode.
    pub transfer_mode: TransferMode,
    /// The Site Manager window.
    pub site_manager: SiteManager,
    /// The pane toolbar commands apply to.
    pub active: PaneId,
    /// The engine, absent in demo mode.
    live: Option<Live>,
    /// Certificates the user approved during this run.
    trusted: Vec<Fingerprint>,
    certificate: Option<CertificatePrompt>,
    /// The latest message for the status bar.
    notice: Option<String>,
    theme_installed: bool,
}

impl App {
    /// The application filled with canned data: two connected sites in the
    /// middle of a site-to-site transfer.
    #[must_use]
    pub fn demo(language: Language) -> Self {
        Self {
            i18n: I18n::new(language),
            theme: Theme::Dark,
            left: demo::left_pane(),
            right: demo::right_pane(),
            queue: demo::queue(),
            log: demo::log(),
            quick_connect: String::new(),
            password: String::new(),
            transfer_mode: TransferMode::Auto,
            site_manager: SiteManager::new(demo::sites()),
            active: PaneId::Left,
            live: None,
            trusted: Vec::new(),
            certificate: None,
            notice: None,
            theme_installed: false,
        }
    }

    /// The application connected to a running engine: the left pane shows the
    /// user's home directory, the right one waits for a site.
    #[must_use]
    pub fn live(language: Language, live: Live) -> Self {
        let empty = |security| Pane {
            title: String::new(),
            security,
            path: String::new(),
            rows: Vec::new(),
            selected: BTreeSet::new(),
        };
        live.send(Request::OpenLocal {
            pane: PaneId::Left,
            path: live::home_directory(),
        });
        Self {
            left: empty(Security::Local),
            right: empty(Security::Offline),
            queue: Vec::new(),
            log: Vec::new(),
            site_manager: SiteManager::new(Vec::new()),
            active: PaneId::Right,
            live: Some(live),
            ..Self::demo(language)
        }
    }

    fn pane_mut(&mut self, pane: PaneId) -> &mut Pane {
        match pane {
            PaneId::Left => &mut self.left,
            PaneId::Right => &mut self.right,
        }
    }

    fn send(&self, request: Request) {
        if let Some(live) = &self.live {
            live.send(request);
        }
    }

    /// Folds the engine's news into the view models.
    fn take_events(&mut self) {
        while let Some(event) = self.live.as_mut().and_then(Live::next_event) {
            self.handle_event(event);
        }
    }

    #[expect(clippy::too_many_lines, reason = "one match arm per kind of event")]
    fn handle_event(&mut self, event: Event) {
        match event {
            Event::PaneOpened {
                pane,
                title,
                security,
            } => {
                let view = self.pane_mut(pane);
                view.title = title;
                view.security = match security {
                    PaneSecurity::Local => Security::Local,
                    PaneSecurity::Clear => Security::Plain,
                    PaneSecurity::Encrypted(protocol) => Security::Encrypted(protocol),
                };
            }
            Event::PaneClosed { pane } => {
                let view = self.pane_mut(pane);
                view.title.clear();
                view.security = Security::Offline;
                view.path.clear();
                view.rows.clear();
                view.selected.clear();
            }
            Event::Listing {
                pane,
                path,
                entries,
            } => {
                let view = self.pane_mut(pane);
                view.path = String::from_utf8_lossy(&path).into_owned();
                view.rows = live::rows(&entries);
                view.selected.clear();
            }
            Event::Log { pane, kind, text } => {
                let side = match pane {
                    Some(PaneId::Left) => LogSide::Left,
                    Some(PaneId::Right) => LogSide::Right,
                    None => LogSide::App,
                };
                let kind = match kind {
                    EngineLogKind::Command => LogKind::Command,
                    EngineLogKind::Reply => LogKind::Reply,
                    EngineLogKind::Note => LogKind::Info,
                    EngineLogKind::Error => LogKind::Error,
                };
                self.log.push(LogLine { side, kind, text });
                if self.log.len() > LOG_LIMIT {
                    self.log.drain(..self.log.len() - LOG_LIMIT);
                }
            }
            Event::CertificateRefused {
                pane,
                site,
                fingerprint,
                reason,
            } => {
                self.certificate = Some(CertificatePrompt {
                    pane,
                    site,
                    fingerprint,
                    reason,
                });
            }
            Event::TransferQueued {
                id,
                name,
                kind,
                source,
                target,
                size,
            } => {
                self.queue.push(QueueItem {
                    id,
                    name: String::from_utf8_lossy(&name).into_owned(),
                    kind: match kind {
                        TransferKind::Download => QueueKind::Download,
                        TransferKind::Upload => QueueKind::Upload,
                        TransferKind::SiteToSite => QueueKind::SiteToSite,
                        TransferKind::LocalCopy => QueueKind::Copy,
                    },
                    source,
                    target,
                    size,
                    state: QueueState::Active {
                        progress: 0.0,
                        bytes_per_second: 0,
                    },
                });
            }
            Event::TransferProgress { id, bytes } => {
                if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
                    // Display only: a rounding error in a progress bar is harmless.
                    #[expect(clippy::cast_precision_loss, reason = "display only")]
                    let progress = item
                        .size
                        .filter(|size| *size > 0)
                        .map_or(0.0, |size| bytes as f32 / size as f32);
                    item.state = QueueState::Active {
                        progress: progress.min(1.0),
                        bytes_per_second: 0,
                    };
                }
            }
            Event::TransferDone { id } => self.set_queue_state(id, QueueState::Done),
            Event::TransferFailed { id, reason } => {
                self.set_queue_state(id, QueueState::Failed(reason));
            }
            Event::Failed { message, .. } => self.notice = Some(message),
        }
    }

    fn set_queue_state(&mut self, id: u64, state: QueueState) {
        if let Some(item) = self.queue.iter_mut().find(|item| item.id == id) {
            item.state = state;
        }
    }

    /// Connects the active pane to the address in the quick-connect box.
    pub fn connect(&mut self) {
        match Site::parse(self.quick_connect.trim()) {
            Ok(mut site) => {
                if site.password.is_none() && !self.password.is_empty() {
                    site.password = Some(self.password.clone());
                }
                self.notice = None;
                // A password typed into the address must not stay on screen.
                self.quick_connect = site.without_password();
                self.connect_to(self.active, site);
            }
            Err(error) => {
                self.notice = Some(self.i18n.t_with(
                    "status-address-invalid",
                    &[("reason", error.to_string().into())],
                ));
            }
        }
    }

    fn connect_to(&self, pane: PaneId, site: Site) {
        let trust = TrustPolicy {
            pinned: self.trusted.clone(),
            ..TrustPolicy::default()
        };
        self.send(Request::Connect { pane, site, trust });
    }

    /// Transfers what is selected in the active pane to the other one.
    pub fn transfer_selection(&mut self) {
        let from = self.active;
        let view = self.pane_mut(from);
        let names: Vec<Vec<u8>> = view
            .selected
            .iter()
            .filter_map(|index| view.rows.get(*index))
            .map(|row| row.raw_name.clone())
            .collect();
        if !names.is_empty() {
            self.send(Request::Transfer { from, names });
        }
    }

    /// Shows a local directory in a pane.
    pub fn open_local(&mut self, pane: PaneId, path: std::path::PathBuf) {
        self.send(Request::OpenLocal { pane, path });
    }

    /// Does what a double click on a row does: enters a folder, transfers a file.
    pub fn open_row(&mut self, pane: PaneId, index: usize) {
        self.apply(pane, vec![PaneAction::Open(index)]);
    }

    fn apply(&mut self, pane: PaneId, actions: Vec<PaneAction>) {
        for action in actions {
            match action {
                PaneAction::Activate => self.active = pane,
                PaneAction::Refresh => self.send(Request::Refresh { pane }),
                PaneAction::GoUp => self.send(Request::ChangeDirectory {
                    pane,
                    path: b"..".to_vec(),
                }),
                PaneAction::GoTo(path) => self.send(Request::ChangeDirectory {
                    pane,
                    path: path.into_bytes(),
                }),
                PaneAction::Open(index) => {
                    let Some(row) = self.pane_mut(pane).rows.get(index) else {
                        continue;
                    };
                    let name = row.raw_name.clone();
                    if row.kind == FileKind::File {
                        // Double-clicking a file transfers it, as in FlashFXP.
                        self.send(Request::Transfer {
                            from: pane,
                            names: vec![name],
                        });
                    } else {
                        self.send(Request::ChangeDirectory { pane, path: name });
                    }
                }
            }
        }
    }

    /// Draws the whole window into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if !self.theme_installed {
            theme::install(&ctx);
            self.theme_installed = true;
        }
        theme::apply(&ctx, self.theme);
        let palette = self.theme.palette();
        self.take_events();

        egui::Panel::top("menu_bar").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status_bar").show(ui, |ui| self.status_bar(ui));

        egui::Panel::bottom("lower")
            .resizable(true)
            .default_size(250.0)
            .min_size(110.0)
            .show(ui, |ui| {
                let log_width = ui.available_width() * 0.42;
                egui::Panel::right("log")
                    .frame(egui::Frame::central_panel(ui.style()))
                    .resizable(true)
                    .default_size(log_width)
                    .min_size(200.0)
                    .show(ui, |ui| {
                        log::show(ui, &self.log, &self.i18n, &palette);
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    queue::show(ui, &self.queue, &self.i18n, &palette);
                });
            });

        let mut left_actions = Vec::new();
        let mut right_actions = Vec::new();
        egui::CentralPanel::default().show(ui, |ui| {
            let half = ui.available_width() / 2.0;
            egui::Panel::left("left_pane")
                .frame(egui::Frame::central_panel(ui.style()))
                .resizable(true)
                .default_size(half)
                .min_size(260.0)
                .show(ui, |ui| {
                    let active = self.active == PaneId::Left;
                    left_actions = file_pane::show(
                        ui,
                        "left_files",
                        &mut self.left,
                        active,
                        &self.i18n,
                        &palette,
                    );
                });
            egui::CentralPanel::default().show(ui, |ui| {
                let active = self.active == PaneId::Right;
                right_actions = file_pane::show(
                    ui,
                    "right_files",
                    &mut self.right,
                    active,
                    &self.i18n,
                    &palette,
                );
            });
        });
        self.apply(PaneId::Left, left_actions);
        self.apply(PaneId::Right, right_actions);

        site_manager::show(&ctx, &mut self.site_manager, &self.i18n, &palette);
        self.certificate_window(&ctx);
    }

    /// Asks whether to trust a certificate the engine refused.
    fn certificate_window(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.certificate else {
            return;
        };
        let palette = self.theme.palette();
        let mut decision = None;
        egui::Window::new(self.i18n.t("certificate-title"))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    icons::show(ui, Icon::Warning, palette.insecure);
                    ui.label(self.i18n.t_with(
                        "certificate-question",
                        &[("host", prompt.site.host.clone().into())],
                    ));
                });
                ui.weak(self.i18n.t_with(
                    "certificate-reason",
                    &[("reason", prompt.reason.clone().into())],
                ));
                ui.add_space(6.0);
                ui.label(self.i18n.t("certificate-fingerprint"));
                ui.add(
                    egui::Label::new(RichText::new(prompt.fingerprint.to_string()).monospace())
                        .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(self.i18n.t("certificate-trust")).clicked() {
                        decision = Some(true);
                    }
                    if ui.button(self.i18n.t("action-cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });

        if let Some(trust) = decision {
            self.answer_certificate(trust);
        }
    }

    /// The fingerprint of the certificate the user is being asked about, if any.
    #[must_use]
    pub fn pending_certificate(&self) -> Option<Fingerprint> {
        self.certificate.as_ref().map(|prompt| prompt.fingerprint)
    }

    /// Answers the certificate question: trusting it connects again with the
    /// certificate approved for the rest of this run.
    pub fn answer_certificate(&mut self, trust: bool) {
        if let Some(prompt) = self.certificate.take()
            && trust
        {
            self.trusted.push(prompt.fingerprint);
            self.connect_to(prompt.pane, prompt.site);
        }
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let t = |key: &str| self.i18n.t(key);
        let mut open_site_manager = false;
        let mut language = None;
        let mut theme = None;

        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("menu-session"), |ui| {
                let _ = ui.button(t("menu-session-quick-connect"));
                let _ = ui.button(t("menu-session-new"));
                ui.separator();
                if ui.button(t("menu-session-exit")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(t("menu-sites"), |ui| {
                open_site_manager |= ui.button(t("menu-sites-manager")).clicked();
                let _ = ui.button(t("menu-sites-key-manager"));
                let _ = ui.button(t("menu-sites-import"));
            });
            ui.menu_button(t("menu-queue"), |ui| {
                let _ = ui.button(t("menu-queue-transfer"));
                ui.separator();
                let _ = ui.button(t("menu-queue-load"));
                let _ = ui.button(t("menu-queue-save"));
                let _ = ui.button(t("menu-queue-clear"));
            });
            ui.menu_button(t("menu-commands"), |ui| {
                let _ = ui.button(t("menu-commands-raw"));
                let _ = ui.button(t("menu-commands-edit"));
            });
            ui.menu_button(t("menu-tools"), |ui| {
                let _ = ui.button(t("menu-tools-compare"));
                let _ = ui.button(t("menu-tools-find"));
                let _ = ui.button(t("menu-tools-sync-browsing"));
                let _ = ui.button(t("menu-tools-schedule"));
                ui.separator();
                let _ = ui.button(t("menu-tools-preferences"));
            });
            ui.menu_button(t("menu-view"), |ui| {
                if ui
                    .radio(self.theme == Theme::Dark, t("menu-view-theme-dark"))
                    .clicked()
                {
                    theme = Some(Theme::Dark);
                }
                if ui
                    .radio(self.theme == Theme::Light, t("menu-view-theme-light"))
                    .clicked()
                {
                    theme = Some(Theme::Light);
                }
                ui.separator();
                ui.menu_button(t("menu-view-language"), |ui| {
                    for candidate in Language::ALL {
                        if ui
                            .radio(self.i18n.language() == candidate, candidate.native_name())
                            .clicked()
                        {
                            language = Some(candidate);
                        }
                    }
                });
            });
            ui.menu_button(t("menu-help"), |ui| {
                let _ = ui.button(t("menu-help-about"));
            });
        });

        if open_site_manager {
            self.site_manager.open = true;
        }
        if let Some(language) = language {
            self.i18n.set_language(language);
        }
        if let Some(theme) = theme {
            self.theme = theme;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let palette = self.theme.palette();
        let mut connect = false;
        let mut disconnect = false;
        let mut transfer = false;

        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let tint = ui.visuals().text_color();
            if icons::button(ui, Icon::Server, &self.i18n.t("sites-title"), tint).clicked() {
                self.site_manager.open = true;
            }
            ui.separator();
            let address = ui.add(
                egui::TextEdit::singleline(&mut self.quick_connect)
                    .hint_text(self.i18n.t("toolbar-quick-connect-hint"))
                    .desired_width(300.0),
            );
            let password = ui.add(
                egui::TextEdit::singleline(&mut self.password)
                    .password(true)
                    .hint_text(self.i18n.t("toolbar-password-hint"))
                    .desired_width(110.0),
            );
            let entered = (address.lost_focus() || password.lost_focus())
                && ui.input(|input| input.key_pressed(egui::Key::Enter));
            connect = icons::button(
                ui,
                Icon::Bolt,
                &self.i18n.t("action-connect"),
                palette.accent,
            )
            .clicked()
                || entered;
            disconnect = ui.button(self.i18n.t("action-disconnect")).clicked();
            ui.separator();
            transfer = icons::button(
                ui,
                Icon::Play,
                &self.i18n.t("action-transfer"),
                palette.done,
            )
            .clicked();
            let _ = icons::button(ui, Icon::Stop, &self.i18n.t("action-abort"), palette.error);
            ui.separator();

            let mode_label = ui.label(self.i18n.t("transfer-mode")).id;
            let modes = [
                (TransferMode::Auto, "transfer-mode-auto"),
                (TransferMode::Binary, "transfer-mode-binary"),
                (TransferMode::Ascii, "transfer-mode-ascii"),
            ];
            let current = modes
                .iter()
                .find(|(mode, _)| *mode == self.transfer_mode)
                .map_or("", |(_, key)| key);
            egui::ComboBox::from_id_salt("transfer_mode")
                .selected_text(self.i18n.t(current))
                .show_ui(ui, |ui| {
                    for (mode, key) in modes {
                        ui.selectable_value(&mut self.transfer_mode, mode, self.i18n.t(key));
                    }
                })
                .response
                .labelled_by(mode_label);
        });
        ui.add_space(3.0);

        if connect {
            self.connect();
        }
        if disconnect {
            self.send(Request::Disconnect { pane: self.active });
        }
        if transfer {
            self.transfer_selection();
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let palette = self.theme.palette();
        ui.horizontal(|ui| {
            let active = self.queue.iter().find_map(|item| match item.state {
                QueueState::Active {
                    bytes_per_second, ..
                } => Some((item.name.clone(), bytes_per_second)),
                _ => None,
            });
            match (&self.notice, active) {
                (Some(notice), _) => {
                    ui.add(egui::Label::new(RichText::new(notice).color(palette.error)).truncate())
                }
                (None, Some((name, bytes_per_second))) => ui.label(self.i18n.t_with(
                    "status-transferring",
                    &[
                        ("name", name.into()),
                        ("speed", format::speed(bytes_per_second).into()),
                    ],
                )),
                (None, None) => ui.weak(self.i18n.t("status-idle")),
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.weak(
                    self.i18n
                        .t_with("queue-items", &[("count", self.queue.len().into())]),
                );
            });
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

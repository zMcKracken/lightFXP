// SPDX-License-Identifier: GPL-3.0-or-later

//! The main window: menu, toolbar, two file panes, queue, log, status bar.

use eframe::egui::{self, Align, Layout};

use crate::i18n::{I18n, Language};
use crate::model::{LogLine, Pane, QueueItem, QueueState, TransferMode};
use crate::theme::{self, Theme};
use crate::ui::icons::{self, Icon};
use crate::ui::site_manager::SiteManager;
use crate::ui::{file_pane, log, queue, site_manager};
use crate::{demo, format};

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
    /// Session transfer mode.
    pub transfer_mode: TransferMode,
    /// The Site Manager window.
    pub site_manager: SiteManager,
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
            transfer_mode: TransferMode::Auto,
            site_manager: SiteManager::new(demo::sites()),
            theme_installed: false,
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

        egui::CentralPanel::default().show(ui, |ui| {
            let half = ui.available_width() / 2.0;
            egui::Panel::left("left_pane")
                .frame(egui::Frame::central_panel(ui.style()))
                .resizable(true)
                .default_size(half)
                .min_size(260.0)
                .show(ui, |ui| {
                    file_pane::show(ui, "left_files", &mut self.left, &self.i18n, &palette);
                });
            egui::CentralPanel::default().show(ui, |ui| {
                file_pane::show(ui, "right_files", &mut self.right, &self.i18n, &palette);
            });
        });

        site_manager::show(&ctx, &mut self.site_manager, &self.i18n, &palette);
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
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let tint = ui.visuals().text_color();
            if icons::button(ui, Icon::Server, &self.i18n.t("sites-title"), tint).clicked() {
                self.site_manager.open = true;
            }
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(&mut self.quick_connect)
                    .hint_text(self.i18n.t("toolbar-quick-connect-hint"))
                    .desired_width(330.0),
            );
            let _ = icons::button(
                ui,
                Icon::Bolt,
                &self.i18n.t("action-connect"),
                palette.accent,
            );
            let _ = ui.button(self.i18n.t("action-disconnect"));
            ui.separator();
            let _ = icons::button(
                ui,
                Icon::Play,
                &self.i18n.t("action-transfer"),
                palette.done,
            );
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
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let active = self.queue.iter().find_map(|item| match item.state {
                QueueState::Active {
                    bytes_per_second, ..
                } => Some((item.name.clone(), bytes_per_second)),
                _ => None,
            });
            match active {
                Some((name, bytes_per_second)) => ui.label(self.i18n.t_with(
                    "status-transferring",
                    &[
                        ("name", name.into()),
                        ("speed", format::speed(bytes_per_second).into()),
                    ],
                )),
                None => ui.weak(self.i18n.t("status-idle")),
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

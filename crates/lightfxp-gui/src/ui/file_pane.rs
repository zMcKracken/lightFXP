// SPDX-License-Identifier: GPL-3.0-or-later

//! One file pane: connection header, path, and the file table.

use eframe::egui::{self, Align, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};

use crate::format;
use crate::i18n::I18n;
use crate::model::{FileKind, Pane, Security};
use crate::theme::Palette;
use crate::ui::icons::{self, Icon};

const ROW_HEIGHT: f32 = 22.0;
const HEADER_HEIGHT: f32 = 24.0;

/// What the user did in a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneAction {
    /// Clicked in the pane: it becomes the active one.
    Activate,
    /// Double-clicked the row with this index.
    Open(usize),
    /// Asked for the parent folder.
    GoUp,
    /// Typed a path and pressed Enter.
    GoTo(String),
    /// Asked for a fresh listing.
    Refresh,
    /// Asked to transfer what is selected to the other pane.
    Transfer,
    /// Asked to queue what is selected.
    Queue,
    /// Asked to delete what is selected.
    Delete,
    /// Asked to rename the selected entry.
    Rename,
    /// Asked for a new folder here.
    NewFolder,
}

/// Draws a pane and returns what the user did in it. `id` distinguishes the
/// two panes' widget state; `active` marks the pane commands apply to.
pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    pane: &mut Pane,
    active: bool,
    i18n: &I18n,
    palette: &Palette,
    display: format::Display,
) -> Vec<PaneAction> {
    let mut actions = Vec::new();
    header(ui, pane, active, i18n, palette, &mut actions);

    let path = ui.add(
        egui::TextEdit::singleline(&mut pane.path)
            .hint_text(i18n.t("pane-path-hint"))
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace),
    );
    if path.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        actions.push(PaneAction::GoTo(pane.path.clone()));
    }
    if path.gained_focus() {
        actions.push(PaneAction::Activate);
    }
    ui.add_space(2.0);

    // Reserve the last line for the summary before the table takes the rest.
    let summary_height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    let table_height = (ui.available_height() - summary_height).max(ROW_HEIGHT * 2.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), table_height),
        Layout::top_down(Align::Min),
        |ui| table(ui, id, pane, i18n, palette, display, &mut actions),
    );

    let (folders, files, bytes) = pane.totals();
    ui.weak(i18n.t_with(
        "pane-summary",
        &[
            ("folders", folders.into()),
            ("files", files.into()),
            ("size", display.size(bytes).into()),
        ],
    ));
    actions
}

fn header(
    ui: &mut egui::Ui,
    pane: &Pane,
    active: bool,
    i18n: &I18n,
    palette: &Palette,
    actions: &mut Vec<PaneAction>,
) {
    ui.horizontal(|ui| {
        let (title, badge, colour) = match &pane.security {
            Security::Local => (i18n.t("pane-local"), None, ui.visuals().text_color()),
            Security::Offline => (
                i18n.t("pane-not-connected"),
                None,
                ui.visuals().weak_text_color(),
            ),
            Security::Plain => (
                pane.title.clone(),
                Some((Icon::Unlock, i18n.t("pane-insecure"))),
                palette.insecure,
            ),
            Security::Encrypted(protocol) => (
                pane.title.clone(),
                Some((
                    Icon::Lock,
                    i18n.t_with("pane-secure", &[("protocol", protocol.clone().into())]),
                )),
                palette.secure,
            ),
        };
        if let Some((icon, hint)) = badge {
            icons::show(ui, icon, colour).on_hover_text(hint);
        }
        // The active pane, the one toolbar commands apply to, carries the accent colour.
        let title = RichText::new(title).strong().size(15.0);
        ui.label(if active {
            title.color(palette.accent)
        } else {
            title
        });
        if let Security::Encrypted(protocol) = &pane.security {
            ui.label(RichText::new(protocol).small().color(colour));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tint = ui.visuals().text_color();
            if icons::button(ui, Icon::Refresh, "", tint)
                .on_hover_text(i18n.t("action-refresh"))
                .clicked()
            {
                actions.push(PaneAction::Refresh);
            }
            if icons::button(ui, Icon::Up, "", tint)
                .on_hover_text(i18n.t("action-up"))
                .clicked()
            {
                actions.push(PaneAction::GoUp);
            }
            if icons::button(ui, Icon::Plus, "", tint)
                .on_hover_text(i18n.t("action-new-folder"))
                .clicked()
            {
                actions.push(PaneAction::Activate);
                actions.push(PaneAction::NewFolder);
            }
        });
    });
}

/// The menu of a right click on a row. Returns what was chosen.
fn row_menu(ui: &mut egui::Ui, i18n: &I18n) -> Option<PaneAction> {
    let mut chosen = None;
    for (key, action) in [
        ("action-transfer", PaneAction::Transfer),
        ("action-queue", PaneAction::Queue),
        ("action-delete", PaneAction::Delete),
        ("action-rename", PaneAction::Rename),
        ("action-new-folder", PaneAction::NewFolder),
        ("action-refresh", PaneAction::Refresh),
    ] {
        if matches!(action, PaneAction::Delete | PaneAction::Refresh) {
            ui.separator();
        }
        if ui.button(i18n.t(key)).clicked() {
            chosen = Some(action);
            ui.close();
        }
    }
    chosen
}

#[expect(clippy::too_many_lines, reason = "the table and what its rows report")]
fn table(
    ui: &mut egui::Ui,
    id: &str,
    pane: &mut Pane,
    i18n: &I18n,
    palette: &Palette,
    display: format::Display,
    actions: &mut Vec<PaneAction>,
) {
    let mut clicked = None;
    let mut opened = None;
    let mut context = None;
    let mut chosen = None;
    let rows = &pane.rows;
    let selected = &pane.selected;

    TableBuilder::new(ui)
        .id_salt(id)
        .striped(true)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(160.0).clip(true))
        .column(Column::auto().at_least(64.0))
        .column(Column::auto().at_least(118.0))
        .column(Column::auto().at_least(84.0))
        .column(Column::auto().at_least(70.0))
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .header(HEADER_HEIGHT, |mut header| {
            for key in [
                "column-name",
                "column-size",
                "column-modified",
                "column-permissions",
                "column-owner",
            ] {
                header.col(|ui| {
                    ui.strong(i18n.t(key));
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, rows.len(), |mut row| {
                let index = row.index();
                let Some(file) = rows.get(index) else {
                    return;
                };
                row.set_selected(selected.contains(&index));

                row.col(|ui| {
                    let (icon, colour) = match file.kind {
                        FileKind::Folder => (Icon::Folder, palette.folder),
                        FileKind::File => (Icon::File, ui.visuals().weak_text_color()),
                        FileKind::Link => (Icon::Link, palette.accent),
                    };
                    icons::show(ui, icon, colour);
                    let name = RichText::new(&file.name);
                    let name = if file.kind == FileKind::Folder {
                        name.strong()
                    } else {
                        name
                    };
                    ui.add(egui::Label::new(name).truncate().selectable(false));
                });
                row.col(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(size) = file.size {
                            ui.add(egui::Label::new(display.size(size)).selectable(false));
                        }
                    });
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&file.modified).selectable(false));
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&file.permissions).monospace().weak())
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(&file.owner).weak())
                            .truncate()
                            .selectable(false),
                    );
                });

                let response = row.response();
                if response.double_clicked() {
                    opened = Some(index);
                } else if response.clicked() {
                    clicked = Some(index);
                } else if response.secondary_clicked() {
                    context = Some(index);
                }
                response.context_menu(|ui| {
                    if let Some(action) = row_menu(ui, i18n) {
                        chosen = Some(action);
                    }
                });
            });
        });

    if let Some(index) = opened {
        actions.push(PaneAction::Activate);
        actions.push(PaneAction::Open(index));
    }
    // A right click on something not selected selects it alone, as file
    // managers do: the menu then speaks of what is under the pointer.
    if let Some(index) = context {
        actions.push(PaneAction::Activate);
        if !pane.selected.contains(&index) {
            pane.selected.clear();
            pane.selected.insert(index);
        }
    }
    if let Some(action) = chosen {
        actions.push(PaneAction::Activate);
        actions.push(action);
    }
    if let Some(index) = clicked {
        actions.push(PaneAction::Activate);
        let additive = ui.input(|input| input.modifiers.command || input.modifiers.shift);
        if !additive {
            pane.selected.clear();
        }
        if !pane.selected.remove(&index) {
            pane.selected.insert(index);
        }
    }
}

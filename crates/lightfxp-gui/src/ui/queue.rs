// SPDX-License-Identifier: GPL-3.0-or-later

//! The transfer queue.

use std::collections::BTreeSet;

use eframe::egui::{self, Align, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};

use crate::format;
use crate::i18n::I18n;
use crate::model::{QueueItem, QueueKind, QueueState};
use crate::theme::Palette;
use crate::ui::icons::{self, Icon};

const ROW_HEIGHT: f32 = 22.0;

/// Where selected items are moved to within the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    /// Before everything else.
    Top,
    /// One place up.
    Up,
    /// One place down.
    Down,
    /// After everything else.
    Bottom,
}

/// What the user did in the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueAction {
    /// Clicked an item: it is selected, alone or with the others.
    Select {
        /// The item.
        id: u64,
        /// Whether the others stay selected.
        additive: bool,
    },
    /// Right-clicked an item: selected alone, unless it already was selected.
    Point(u64),
    /// Double-clicked an item.
    Open(u64),
    /// Asked to show the folder an item comes from, or the one it goes to.
    Reveal {
        /// The item.
        id: u64,
        /// The folder it goes to, not the one it comes from.
        target: bool,
    },
    /// Asked to remove the selected items.
    Remove,
    /// Asked to move the selected items.
    Move(Shift),
    /// Asked to try the selected failed items again.
    Reset,
    /// Asked to set the selected items aside as failed.
    MarkFailed,
    /// Asked to try every failed item again.
    ResetAllFailed,
    /// Asked to remove every failed item.
    ClearFailed,
    /// Asked to empty the queue.
    Clear,
}

/// The menu of a right click on an item. Returns what was chosen.
fn item_menu(ui: &mut egui::Ui, id: u64, i18n: &I18n) -> Option<QueueAction> {
    let groups: [&[(&str, QueueAction)]; 5] = [
        &[("queue-remove", QueueAction::Remove)],
        &[
            ("queue-move-top", QueueAction::Move(Shift::Top)),
            ("queue-move-up", QueueAction::Move(Shift::Up)),
            ("queue-move-down", QueueAction::Move(Shift::Down)),
            ("queue-move-bottom", QueueAction::Move(Shift::Bottom)),
        ],
        &[
            (
                "queue-open-source",
                QueueAction::Reveal { id, target: false },
            ),
            (
                "queue-open-target",
                QueueAction::Reveal { id, target: true },
            ),
        ],
        &[
            ("queue-reset", QueueAction::Reset),
            ("queue-mark-failed", QueueAction::MarkFailed),
        ],
        &[
            ("queue-reset-all-failed", QueueAction::ResetAllFailed),
            ("queue-clear-failed", QueueAction::ClearFailed),
            ("menu-queue-clear", QueueAction::Clear),
        ],
    ];
    let mut chosen = None;
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            ui.separator();
        }
        for (key, action) in group {
            if ui.button(i18n.t(key)).clicked() {
                chosen = Some(*action);
                ui.close();
            }
        }
    }
    chosen
}

/// Draws the queue panel and returns what the user did in it.
pub fn show(
    ui: &mut egui::Ui,
    queue: &[QueueItem],
    selected: &BTreeSet<u64>,
    i18n: &I18n,
    palette: &Palette,
    (display, text_size, autosize): (format::Display, Option<f32>, bool),
) -> Vec<QueueAction> {
    let mut actions = Vec::new();
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n.t("pane-queue")).strong());
        ui.weak(i18n.t_with("queue-items", &[("count", queue.len().into())]));
    });

    // FlashFXP "Fonts: Queue Window" and "Auto size queue list columns":
    // columns as wide as what is in them, or as wide as they were left.
    let row_height = crate::theme::list_text_size(ui, text_size, ROW_HEIGHT);
    let column = |width: f32| {
        if autosize {
            Column::auto().at_least(width)
        } else {
            Column::initial(width).at_least(40.0)
        }
    };
    TableBuilder::new(ui)
        .id_salt("queue")
        .striped(true)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(150.0).clip(true))
        .column(column(190.0))
        .column(column(64.0))
        .column(Column::initial(150.0).at_least(100.0))
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .header(ROW_HEIGHT, |mut header| {
            for key in [
                "column-name",
                "queue-column-route",
                "column-size",
                "queue-column-progress",
            ] {
                header.col(|ui| {
                    ui.strong(i18n.t(key));
                });
            }
        })
        .body(|body| {
            body.rows(row_height, queue.len(), |mut row| {
                let Some(item) = queue.get(row.index()) else {
                    return;
                };
                row.set_selected(selected.contains(&item.id));
                row.col(|ui| {
                    ui.add(egui::Label::new(&item.name).truncate().selectable(false));
                });
                row.col(|ui| route(ui, item, i18n, palette));
                row.col(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(size) = item.size {
                            ui.label(display.size(size));
                        }
                    });
                });
                row.col(|ui| state(ui, &item.state, i18n, palette, display));

                let response = row.response();
                if response.double_clicked() {
                    actions.push(QueueAction::Open(item.id));
                } else if response.clicked() {
                    let additive = response
                        .ctx
                        .input(|input| input.modifiers.command || input.modifiers.shift);
                    actions.push(QueueAction::Select {
                        id: item.id,
                        additive,
                    });
                } else if response.secondary_clicked() {
                    actions.push(QueueAction::Point(item.id));
                }
                response.context_menu(|ui| {
                    if let Some(action) = item_menu(ui, item.id, i18n) {
                        actions.push(action);
                    }
                });
            });
        });
    actions
}

/// Source, an arrow that tells the kind of transfer, target.
fn route(ui: &mut egui::Ui, item: &QueueItem, i18n: &I18n, palette: &Palette) {
    let (arrow, kind_key) = match item.kind {
        QueueKind::Download => (Icon::Download, "queue-kind-download"),
        QueueKind::Upload => (Icon::Upload, "queue-kind-upload"),
        QueueKind::SiteToSite => (Icon::SiteToSite, "queue-kind-fxp"),
        QueueKind::Copy => (Icon::Download, "queue-kind-copy"),
        QueueKind::Action => (Icon::Bolt, "queue-kind-action"),
    };
    ui.label(&item.source);
    icons::show(ui, arrow, palette.accent).on_hover_text(i18n.t(kind_key));
    ui.add(egui::Label::new(&item.target).truncate());
}

fn state(
    ui: &mut egui::Ui,
    state: &QueueState,
    i18n: &I18n,
    palette: &Palette,
    display: format::Display,
) {
    match state {
        QueueState::Pending => {
            ui.weak(i18n.t("queue-state-pending"));
        }
        QueueState::Active {
            progress,
            existing,
            bytes_per_second,
        } => {
            let text = format!(
                "{:.0}%  {}",
                progress * 100.0,
                display.speed(*bytes_per_second)
            );
            let fill = palette.chosen.progress_fill(ui.visuals().selection.bg_fill);
            let bar = ui.add(
                egui::ProgressBar::new(*progress)
                    .text(RichText::new(text).small())
                    .fill(fill)
                    .desired_height(ROW_HEIGHT - 6.0),
            );
            // FlashFXP "Transfer Progress bar: Existing Progress": what a
            // resumed file already had is marked along the bottom of the
            // bar, in the colour chosen for it.
            if let Some(colour) = palette.chosen.progress_existing
                && *existing > 0.0
            {
                let mut had = bar.rect;
                had.set_width(bar.rect.width() * existing.min(*progress).clamp(0.0, 1.0));
                had.min.y = had.max.y - 3.0;
                ui.painter().rect_filled(had, 1.0, colour);
            }
        }
        QueueState::Done => {
            icons::show(ui, Icon::Check, palette.done);
            ui.label(RichText::new(i18n.t("queue-state-done")).color(palette.done));
        }
        QueueState::Skipped(reason) => {
            ui.add(
                egui::Label::new(RichText::new(i18n.t("queue-state-skipped")).weak()).truncate(),
            )
            .on_hover_text(reason);
        }
        QueueState::Failed(reason) => {
            icons::show(ui, Icon::Cross, palette.error);
            let text = RichText::new(i18n.t("queue-state-failed")).color(palette.error);
            ui.add(egui::Label::new(text).truncate())
                .on_hover_text(reason);
        }
    }
}

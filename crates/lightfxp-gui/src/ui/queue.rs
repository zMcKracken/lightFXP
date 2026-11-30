// SPDX-License-Identifier: GPL-3.0-or-later

//! The transfer queue.

use eframe::egui::{self, Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};

use crate::format;
use crate::i18n::I18n;
use crate::model::{QueueItem, QueueKind, QueueState};
use crate::theme::Palette;
use crate::ui::icons::{self, Icon};

const ROW_HEIGHT: f32 = 22.0;

/// Draws the queue panel.
pub fn show(
    ui: &mut egui::Ui,
    queue: &[QueueItem],
    i18n: &I18n,
    palette: &Palette,
    display: format::Display,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n.t("pane-queue")).strong());
        ui.weak(i18n.t_with("queue-items", &[("count", queue.len().into())]));
    });

    TableBuilder::new(ui)
        .id_salt("queue")
        .striped(true)
        .resizable(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(150.0).clip(true))
        .column(Column::auto().at_least(190.0))
        .column(Column::auto().at_least(64.0))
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
            body.rows(ROW_HEIGHT, queue.len(), |mut row| {
                let Some(item) = queue.get(row.index()) else {
                    return;
                };
                row.col(|ui| {
                    ui.add(egui::Label::new(&item.name).truncate());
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
            });
        });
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
            bytes_per_second,
        } => {
            let text = format!(
                "{:.0}%  {}",
                progress * 100.0,
                display.speed(*bytes_per_second)
            );
            ui.add(
                egui::ProgressBar::new(*progress)
                    .text(RichText::new(text).small())
                    .fill(
                        palette
                            .chosen
                            .progress
                            .unwrap_or(ui.visuals().selection.bg_fill),
                    )
                    .desired_height(ROW_HEIGHT - 6.0),
            );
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

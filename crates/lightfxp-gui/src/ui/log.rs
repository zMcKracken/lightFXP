// SPDX-License-Identifier: GPL-3.0-or-later

//! The status log: the dialogue with the servers.

use eframe::egui::{self, RichText};

use crate::i18n::I18n;
use crate::model::{LogKind, LogLine, LogSide, LogView};
use crate::theme::Palette;

/// Draws the log panel.
pub fn show(
    ui: &mut egui::Ui,
    lines: &[LogLine],
    i18n: &I18n,
    palette: &Palette,
    (timestamps, tags): (bool, bool),
    text_size: Option<f32>,
    view: &mut LogView,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(i18n.t("pane-status")).strong());
        // FlashFXP's two views of the status window.
        ui.selectable_value(view, LogView::Session, i18n.t("log-view-session"));
        ui.selectable_value(view, LogView::Transfers, i18n.t("log-view-transfers"));
    });
    let view = *view;

    let background = palette
        .chosen
        .log_background
        .unwrap_or(ui.visuals().extreme_bg_color);
    egui::Frame::new()
        .fill(background)
        .inner_margin(6)
        .corner_radius(4)
        .show(ui, |ui| {
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for line in lines.iter().filter(|line| view.shows(line)) {
                        let tag = match line.side {
                            LogSide::Left => "[L]",
                            LogSide::Right => "[R]",
                            LogSide::App => "   ",
                        };
                        let colour = match (line.kind, line.side) {
                            (LogKind::Command, _) => palette.command,
                            (LogKind::Reply, LogSide::Right) => palette.reply_right,
                            (LogKind::Reply, _) => palette.reply_left,
                            (LogKind::Error, _) => palette.error,
                            (LogKind::Info, _) => palette.info,
                        };
                        // FlashFXP "Status window > Timestamp" and
                        // "Identification Tags".
                        let mut text = String::new();
                        if timestamps && !line.time.is_empty() {
                            text.push_str(&line.time);
                            text.push(' ');
                        }
                        if tags {
                            text.push_str(tag);
                            text.push(' ');
                        }
                        text.push_str(&line.text);
                        // "Status Window: Queue Completed" for the line
                        // that says a queue ended, "URL" for addresses.
                        let colour = palette
                            .chosen
                            .log_queue_completed
                            .filter(|_| line.text.starts_with("Queue completed"))
                            .unwrap_or(colour);
                        // FlashFXP "Fonts: Status Window".
                        let mut font = egui::TextStyle::Monospace.resolve(ui.style());
                        if let Some(size) = text_size {
                            font.size = size;
                        }
                        let mut job = egui::text::LayoutJob::default();
                        let mut drawn = 0;
                        let plain = |colour| egui::TextFormat {
                            font_id: font.clone(),
                            color: colour,
                            ..egui::TextFormat::default()
                        };
                        if let Some(url_colour) = palette.chosen.log_url {
                            for range in crate::theme::url_ranges(&text) {
                                if let Some(before) = text.get(drawn..range.start) {
                                    job.append(before, 0.0, plain(colour));
                                }
                                if let Some(url) = text.get(range.clone()) {
                                    job.append(url, 0.0, plain(url_colour));
                                }
                                drawn = range.end;
                            }
                        }
                        if let Some(rest) = text.get(drawn..) {
                            job.append(rest, 0.0, plain(colour));
                        }
                        ui.add(egui::Label::new(job).extend());
                    }
                });
        });
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The status log: the dialogue with the servers.

use eframe::egui::{self, RichText};

use crate::i18n::I18n;
use crate::model::{LogKind, LogLine, LogSide};
use crate::theme::Palette;

/// Draws the log panel.
pub fn show(
    ui: &mut egui::Ui,
    lines: &[LogLine],
    i18n: &I18n,
    palette: &Palette,
    (timestamps, tags): (bool, bool),
) {
    ui.label(RichText::new(i18n.t("pane-status")).strong());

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
                    for line in lines {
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
                        ui.add(
                            egui::Label::new(RichText::new(text).monospace().color(colour))
                                .extend(),
                        );
                    }
                });
        });
}

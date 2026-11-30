// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours and visual style, in a dark and a light variant.

use eframe::egui::{self, Color32, Stroke};
use lightfxp_config::settings::Colours;

/// Which variant of the interface is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    /// Light text on a dark background.
    Dark,
    /// Dark text on a light background.
    Light,
}

/// Colours with a meaning, as opposed to egui's structural ones.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Brand accent: the beam of the icon.
    pub accent: Color32,
    /// Folders in file lists.
    pub folder: Color32,
    /// Commands sent to a server.
    pub command: Color32,
    /// Replies from the left pane's server.
    pub reply_left: Color32,
    /// Replies from the right pane's server.
    pub reply_right: Color32,
    /// Errors.
    pub error: Color32,
    /// Notes from the application.
    pub info: Color32,
    /// An encrypted connection.
    pub secure: Color32,
    /// An unencrypted or legacy connection.
    pub insecure: Color32,
    /// A finished transfer.
    pub done: Color32,
    /// What the preferences say about colours, where they say anything.
    pub chosen: Chosen,
}

/// The colours a person chose in Preferences > Interface > Colors. Each is
/// absent until chosen: the theme's own colour is then used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Chosen {
    /// "File Listing: Text".
    pub list_text: Option<Color32>,
    /// "File Listing: Background".
    pub list_background: Option<Color32>,
    /// "File Listing: Background (offline)".
    pub list_background_offline: Option<Color32>,
    /// "Information Bar: Active": the title of the pane commands apply to.
    pub bar_active: Option<Color32>,
    /// "Information Bar: Normal": the title of the other pane.
    pub bar_normal: Option<Color32>,
    /// "Status Window: Background".
    pub log_background: Option<Color32>,
    /// "Transfer Progress bar: New Progress".
    pub progress: Option<Color32>,
    /// "Display skip items in (colour)": names the skip list would leave out.
    pub skipped: Option<Color32>,
}

impl Chosen {
    /// Nothing chosen: the theme as it is.
    pub const NONE: Self = Self {
        list_text: None,
        list_background: None,
        list_background_offline: None,
        bar_active: None,
        bar_normal: None,
        log_background: None,
        progress: None,
        skipped: None,
    };
}

/// A colour written as `#rrggbb`, `rrggbb` or `#rgb`. Anything else, an
/// empty text included, is no colour.
#[must_use]
pub fn parse_colour(text: &str) -> Option<Color32> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.is_ascii() {
        return None;
    }
    let channel = |from: usize, len: usize| {
        let part = digits.get(from..from + len)?;
        let value = u8::from_str_radix(part, 16).ok()?;
        // One digit stands for the same digit twice: `f` is `ff`.
        Some(if len == 1 { value * 17 } else { value })
    };
    match digits.len() {
        6 => Some(Color32::from_rgb(
            channel(0, 2)?,
            channel(2, 2)?,
            channel(4, 2)?,
        )),
        3 => Some(Color32::from_rgb(
            channel(0, 1)?,
            channel(1, 1)?,
            channel(2, 1)?,
        )),
        _ => None,
    }
}

impl Palette {
    /// The palette with the colours of the preferences in place of the
    /// theme's, wherever one was chosen and can be read.
    #[must_use]
    pub fn with_preferences(mut self, colours: &Colours, skipped: &str) -> Self {
        let or = |chosen: &str, own: Color32| parse_colour(chosen).unwrap_or(own);
        self.command = or(&colours.log_command, self.command);
        self.reply_left = or(&colours.log_reply_left, self.reply_left);
        self.reply_right = or(&colours.log_reply_right, self.reply_right);
        self.error = or(&colours.log_error, self.error);
        self.info = or(&colours.log_info, self.info);
        self.chosen = Chosen {
            list_text: parse_colour(&colours.list_text),
            list_background: parse_colour(&colours.list_background),
            list_background_offline: parse_colour(&colours.list_background_offline),
            bar_active: parse_colour(&colours.bar_active),
            bar_normal: parse_colour(&colours.bar_normal),
            log_background: parse_colour(&colours.log_background),
            progress: parse_colour(&colours.progress_new),
            skipped: parse_colour(skipped),
        };
        self
    }
}

impl Theme {
    /// The semantic colours of this variant.
    #[must_use]
    pub const fn palette(self) -> Palette {
        match self {
            Self::Dark => Palette {
                accent: Color32::from_rgb(0xff, 0xc2, 0x33),
                folder: Color32::from_rgb(0xff, 0xd0, 0x6b),
                command: Color32::from_rgb(0x9a, 0xa7, 0xc7),
                reply_left: Color32::from_rgb(0x8f, 0xd1, 0xa8),
                reply_right: Color32::from_rgb(0x86, 0xc5, 0xf0),
                error: Color32::from_rgb(0xff, 0x7b, 0x72),
                info: Color32::from_rgb(0xff, 0xc2, 0x33),
                secure: Color32::from_rgb(0x6c, 0xd4, 0x8f),
                insecure: Color32::from_rgb(0xff, 0x9f, 0x43),
                done: Color32::from_rgb(0x6c, 0xd4, 0x8f),
                chosen: Chosen::NONE,
            },
            Self::Light => Palette {
                accent: Color32::from_rgb(0xd9, 0x7a, 0x00),
                folder: Color32::from_rgb(0xb8, 0x6a, 0x00),
                command: Color32::from_rgb(0x55, 0x60, 0x7d),
                reply_left: Color32::from_rgb(0x1c, 0x7c, 0x45),
                reply_right: Color32::from_rgb(0x12, 0x62, 0xa3),
                error: Color32::from_rgb(0xc6, 0x28, 0x28),
                info: Color32::from_rgb(0xa8, 0x5d, 0x00),
                secure: Color32::from_rgb(0x1c, 0x7c, 0x45),
                insecure: Color32::from_rgb(0xc2, 0x5a, 0x00),
                done: Color32::from_rgb(0x1c, 0x7c, 0x45),
                chosen: Chosen::NONE,
            },
        }
    }

    const fn egui_theme(self) -> egui::Theme {
        match self {
            Self::Dark => egui::Theme::Dark,
            Self::Light => egui::Theme::Light,
        }
    }
}

/// Installs both variants' visuals. Call once at start-up.
pub fn install(ctx: &egui::Context) {
    ctx.set_visuals_of(egui::Theme::Dark, dark_visuals());
    ctx.set_visuals_of(egui::Theme::Light, light_visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.menu_margin = egui::Margin::same(6);
    });
}

/// Switches to a variant.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(theme.egui_theme());
}

fn dark_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    let accent = Theme::Dark.palette().accent;
    visuals.panel_fill = Color32::from_rgb(0x16, 0x1c, 0x30);
    visuals.window_fill = Color32::from_rgb(0x1b, 0x22, 0x3a);
    visuals.extreme_bg_color = Color32::from_rgb(0x0f, 0x14, 0x26);
    visuals.faint_bg_color = Color32::from_rgb(0x1b, 0x22, 0x39);
    visuals.code_bg_color = Color32::from_rgb(0x0f, 0x14, 0x26);
    visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x2c, 0x36, 0x58));
    visuals.selection.bg_fill = Color32::from_rgb(0x2f, 0x4a, 0x86);
    visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0xe8, 0xec, 0xff));
    visuals.hyperlink_color = accent;
    visuals.widgets.noninteractive.bg_fill = visuals.panel_fill;
    visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0, Color32::from_rgb(0x2a, 0x33, 0x52));
    visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0, Color32::from_rgb(0xc9, 0xd1, 0xe8));
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(0x24, 0x2d, 0x4a);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x24, 0x2d, 0x4a);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x2e, 0x39, 0x5e);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x38, 0x45, 0x70);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent);
    visuals
}

fn light_visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::light();
    let accent = Theme::Light.palette().accent;
    visuals.panel_fill = Color32::from_rgb(0xf3, 0xf5, 0xfa);
    visuals.window_fill = Color32::from_rgb(0xfb, 0xfc, 0xff);
    visuals.extreme_bg_color = Color32::WHITE;
    visuals.faint_bg_color = Color32::from_rgb(0xf4, 0xf6, 0xfb);
    visuals.selection.bg_fill = Color32::from_rgb(0xc9, 0xdb, 0xff);
    visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0x14, 0x1a, 0x30));
    visuals.hyperlink_color = accent;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, accent);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, accent);
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_as_they_are_written() {
        assert_eq!(
            parse_colour("#ff5555"),
            Some(Color32::from_rgb(255, 85, 85))
        );
        assert_eq!(parse_colour("00FF7f"), Some(Color32::from_rgb(0, 255, 127)));
        assert_eq!(
            parse_colour(" #abc "),
            Some(Color32::from_rgb(0xaa, 0xbb, 0xcc))
        );
        assert_eq!(parse_colour("#000"), Some(Color32::BLACK));
        for not_a_colour in ["", "#", "red", "#12345", "#1234567", "#gggggg", "#ééé"] {
            assert_eq!(parse_colour(not_a_colour), None, "{not_a_colour}");
        }
    }

    #[test]
    fn the_preferences_replace_only_the_colours_they_name() {
        for theme in [Theme::Dark, Theme::Light] {
            let own = theme.palette();
            let untouched = own.with_preferences(&Colours::default(), "");
            assert_eq!(untouched.command, own.command);
            assert_eq!(untouched.error, own.error);
            assert_eq!(untouched.chosen, Chosen::default());

            let colours = Colours {
                log_command: "#010203".to_owned(),
                log_error: "not a colour".to_owned(),
                list_background: "#102030".to_owned(),
                bar_active: "#fff".to_owned(),
                progress_new: "#00ff00".to_owned(),
                ..Colours::default()
            };
            let chosen = own.with_preferences(&colours, "#ff5555");
            assert_eq!(chosen.command, Color32::from_rgb(1, 2, 3));
            assert_eq!(
                chosen.error, own.error,
                "what cannot be read changes nothing"
            );
            assert_eq!(chosen.reply_left, own.reply_left);
            assert_eq!(
                chosen.chosen.list_background,
                Some(Color32::from_rgb(16, 32, 48))
            );
            assert_eq!(chosen.chosen.list_text, None);
            assert_eq!(chosen.chosen.bar_active, Some(Color32::WHITE));
            assert_eq!(chosen.chosen.progress, Some(Color32::from_rgb(0, 255, 0)));
            assert_eq!(chosen.chosen.skipped, Some(Color32::from_rgb(255, 85, 85)));
        }
    }
}

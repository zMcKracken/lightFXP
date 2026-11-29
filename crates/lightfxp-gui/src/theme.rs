// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours and visual style, in a dark and a light variant.

use eframe::egui::{self, Color32, Stroke};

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

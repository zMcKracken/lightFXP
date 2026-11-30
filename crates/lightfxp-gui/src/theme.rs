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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// "Transfer Progress bar: Existing Progress": the part of a resumed
    /// file that was already there.
    pub progress_existing: Option<Color32>,
    /// "Transfer Progress bar: Blend with window theme".
    pub progress_blend: bool,
    /// "Status Window: Queue Completed": the line that says a queue ended.
    pub log_queue_completed: Option<Color32>,
    /// "Status Window: URL": addresses within the lines of the log.
    pub log_url: Option<Color32>,
    /// "Display skip items in (colour)": names the skip list would leave out.
    pub skipped: Option<Color32>,
}

impl Default for Chosen {
    fn default() -> Self {
        Self::NONE
    }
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
        progress_existing: None,
        progress_blend: true,
        log_queue_completed: None,
        log_url: None,
        skipped: None,
    };

    /// The colour of the progress bar: the one chosen, mixed half and half
    /// with the theme's own if it is to blend in; the theme's if none was.
    #[must_use]
    pub fn progress_fill(&self, theme: Color32) -> Color32 {
        match self.progress {
            Some(chosen) if self.progress_blend => mix(chosen, theme),
            Some(chosen) => chosen,
            None => theme,
        }
    }
}

/// Two colours, half and half.
fn mix(one: Color32, other: Color32) -> Color32 {
    let half = u8::midpoint;
    Color32::from_rgb(
        half(one.r(), other.r()),
        half(one.g(), other.g()),
        half(one.b(), other.b()),
    )
}

/// Where the addresses in a line of text are: the byte ranges of what
/// starts with a scheme (`ftp://`, `sftp://`, `https://` and the like) and
/// goes on to the next space or the end.
#[must_use]
pub fn url_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    const SCHEMES: [&str; 6] = [
        "ftpes://", "ftps://", "sftp://", "ftp://", "https://", "http://",
    ];
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(rest) = text.get(from..) {
        let next = SCHEMES.iter().filter_map(|scheme| rest.find(scheme)).min();
        let Some(at) = next else {
            break;
        };
        let start = from + at;
        let length = text
            .get(start..)
            .and_then(|url| url.find(char::is_whitespace))
            .unwrap_or(text.len() - start);
        found.push(start..start + length);
        from = start + length;
    }
    found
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
            progress_existing: parse_colour(&colours.progress_existing),
            progress_blend: colours.progress_blend,
            log_queue_completed: parse_colour(&colours.log_queue_completed),
            log_url: parse_colour(&colours.log_url),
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

/// FlashFXP "Fonts": the size a font setting names. The setting is
/// written as FlashFXP writes it, a name and a size (`Tahoma, 9`), or as
/// a size alone; the last number in it is the size, in points, kept
/// between 6 and 48. The name is not used: the fonts are the program's own.
#[must_use]
pub fn font_size(setting: &str) -> Option<f32> {
    setting
        .split(|character: char| !(character.is_ascii_digit() || character == '.'))
        .filter_map(|word| word.parse::<f32>().ok())
        .next_back()
        .filter(|size| size.is_finite() && *size > 0.0)
        .map(|size| size.clamp(6.0, 48.0))
}

/// FlashFXP "Fonts: Application": gives ordinary text this size and every
/// other kind of text a size in proportion; `None` puts all back as the
/// interface has it by itself.
pub fn set_text_size(ctx: &egui::Context, body: Option<f32>) {
    let usual = egui::Style::default().text_styles;
    let ordinary = usual
        .get(&egui::TextStyle::Body)
        .map_or(12.5, |font| font.size);
    let scale = body.map_or(1.0, |size| size / ordinary);
    ctx.all_styles_mut(|style| {
        for (kind, font) in &usual {
            if let Some(shown) = style.text_styles.get_mut(kind) {
                shown.size = font.size * scale;
            }
        }
    });
}

/// Gives the text of a list a size of its own, for what is drawn in `ui`
/// from here on. Returns the height its rows need, at least `usual`.
pub fn list_text_size(ui: &mut egui::Ui, size: Option<f32>, usual: f32) -> f32 {
    let Some(size) = size else {
        return usual;
    };
    for kind in [
        egui::TextStyle::Body,
        egui::TextStyle::Button,
        egui::TextStyle::Monospace,
    ] {
        if let Some(font) = ui.style_mut().text_styles.get_mut(&kind) {
            font.size = size;
        }
    }
    usual.max(size + 9.5)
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

    #[test]
    fn the_addresses_in_a_line_of_the_log_are_found() {
        let found = |text: &str| -> Vec<String> {
            url_ranges(text)
                .into_iter()
                .map(|range| text[range].to_owned())
                .collect()
        };
        assert_eq!(
            found("Connecting to ftp://files.example.net:2121/pub now"),
            ["ftp://files.example.net:2121/pub"]
        );
        assert_eq!(
            found("see https://example.net/a and sftp://box/b"),
            ["https://example.net/a", "sftp://box/b"]
        );
        // The longest scheme that fits is the one meant, and an address
        // may be the whole line or its end.
        assert_eq!(
            found("ftpes://secure.example.net"),
            ["ftpes://secure.example.net"]
        );
        assert_eq!(
            found("ftps://a ftp://b http://c"),
            ["ftps://a", "ftp://b", "http://c"]
        );
        assert!(found("227 Entering Passive Mode (127,0,0,1,4,0)").is_empty());
        assert!(found("").is_empty());
        // Letters that are not ASCII before an address do not put it elsewhere.
        assert_eq!(found("città: ftp://x/è"), ["ftp://x/è"]);
    }

    #[test]
    fn the_progress_bar_takes_the_colour_chosen_blended_or_not() {
        let theme = Color32::from_rgb(0, 100, 200);
        let chosen = Color32::from_rgb(200, 100, 0);
        let mut colours = Chosen::NONE;
        assert_eq!(
            colours.progress_fill(theme),
            theme,
            "none chosen: the theme's"
        );
        colours.progress = Some(chosen);
        assert!(colours.progress_blend, "FlashFXP blends unless told not to");
        assert_eq!(
            colours.progress_fill(theme),
            Color32::from_rgb(100, 100, 100),
            "half and half"
        );
        colours.progress_blend = false;
        assert_eq!(colours.progress_fill(theme), chosen);
    }

    #[test]
    fn the_size_of_a_font_is_the_last_number_of_its_setting() {
        assert_eq!(font_size("Tahoma, 9"), Some(9.0));
        assert_eq!(font_size("13"), Some(13.0));
        assert_eq!(font_size("Segoe UI 10.5"), Some(10.5));
        assert_eq!(font_size("Font 2 Name, 11, bold"), Some(11.0));
        // Kept within what can be read and what fits.
        assert_eq!(font_size("Tiny, 1"), Some(6.0));
        assert_eq!(font_size("Huge, 400"), Some(48.0));
        for none in ["", "Tahoma", "  ", "Tahoma, 0", "..."] {
            assert_eq!(font_size(none), None, "{none}");
        }
    }
}

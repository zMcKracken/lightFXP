// SPDX-License-Identifier: GPL-3.0-or-later

//! Graphical client.

use eframe::egui;
use lightfxp_gui::{App, Language};

const ICON: &[u8] = include_bytes!("../../../assets/icon-256.png");

fn main() -> eframe::Result {
    let language = language_from_args()
        .or_else(language_from_environment)
        .unwrap_or(Language::English);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("LightFXP")
        .with_app_id("lightfxp")
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([920.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let demo = std::env::args().any(|argument| argument == "--demo");
    eframe::run_native(
        "LightFXP",
        options,
        Box::new(move |creation| {
            // `--demo` shows canned data without touching the network.
            let app = if demo {
                App::demo(language)
            } else {
                App::live(
                    language,
                    lightfxp_gui::live::Live::start(creation.egui_ctx.clone())?,
                )
            };
            Ok(Box::new(app))
        }),
    )
}

/// `--lang <code>` on the command line.
fn language_from_args() -> Option<Language> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--lang" {
            return args.next().as_deref().and_then(Language::from_code);
        }
        if let Some(code) = arg.strip_prefix("--lang=") {
            return Language::from_code(code);
        }
    }
    None
}

/// The language of the user's session, from the usual POSIX variables.
fn language_from_environment() -> Option<Language> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .and_then(|value| Language::from_code(&value))
}

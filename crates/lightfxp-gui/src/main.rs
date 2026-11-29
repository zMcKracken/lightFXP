// SPDX-License-Identifier: GPL-3.0-or-later

//! Graphical client.

use eframe::egui;
use lightfxp_config::Store;
use lightfxp_config::keeper::SystemKeeper;
use lightfxp_gui::profile::Profile;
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
    let data_folder = option_from_args("--data-folder").map(std::path::PathBuf::from);
    eframe::run_native(
        "LightFXP",
        options,
        Box::new(move |creation| {
            // `--demo` shows canned data without touching the network or the disk.
            let app = if demo {
                App::demo(language)
            } else {
                let store = Store::discover(data_folder.as_deref())?;
                let keeper = SystemKeeper::for_folder(store.folder());
                let mut profile = Profile::load(store)?.with_keeper(Box::new(keeper));
                profile.unlock_from_keeper();
                // A language chosen in the preferences wins over the system's.
                let language = Language::from_code(&profile.settings.general.language)
                    .filter(|_| language_from_args().is_none())
                    .unwrap_or(language);
                App::with_profile(
                    language,
                    lightfxp_gui::live::Live::start(creation.egui_ctx.clone())?,
                    profile,
                )
            };
            Ok(Box::new(app))
        }),
    )
}

/// The value of `--name value` or `--name=value` on the command line.
fn option_from_args(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == name {
            return args.next();
        }
        if let Some(value) = arg
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('='))
        {
            return Some(value.to_owned());
        }
    }
    None
}

/// `--lang <code>` on the command line.
fn language_from_args() -> Option<Language> {
    option_from_args("--lang")
        .as_deref()
        .and_then(Language::from_code)
}

/// The language of the user's session, from the usual POSIX variables.
fn language_from_environment() -> Option<Language> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .and_then(|value| Language::from_code(&value))
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Graphical client.

// A program with windows of its own does not also open a console on
// Windows; debug builds keep it, for what they print.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    // `--renderer vulkan` (or dx12, metal, gl): for a machine whose usual
    // way of drawing does not work. Without it the system's own is used.
    if let Some(name) = option_from_args("--renderer") {
        let Some(backends) = renderer(&name) else {
            eprintln!("error: `{name}` is not a renderer: use dx12, vulkan, metal or gl");
            std::process::exit(2);
        };
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
            setup.instance_descriptor.backends = backends;
        }
    }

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
                let mut app = App::with_profile(
                    language,
                    lightfxp_gui::live::Live::start(creation.egui_ctx.clone())?,
                    profile,
                );
                // A real run: "On Transfer Complete" may turn the computer off.
                app.allow_power_actions();
                // The sounds of the preferences are played, on a thread of
                // their own; without it the program is only silent.
                let due = app.sound_events();
                let _ = std::thread::Builder::new()
                    .name("sounds".to_owned())
                    .spawn(move || lightfxp_gui::sounds::play(&due));
                // "Minimize to system tray" has a tray to minimise to.
                if let Some(tray) =
                    lightfxp_gui::system_tray::SystemTray::new(&creation.egui_ctx, ICON)
                {
                    app.use_tray(Box::new(tray));
                }
                // The update check has the web to ask, and a browser to
                // show the page of a new version in.
                app.use_updates(
                    lightfxp_gui::updates::fetch,
                    lightfxp_gui::updates::RELEASES,
                    open_page,
                );
                // What is deleted on this computer can go to its bin.
                app.use_system_bin();
                // And the clipboard is read, while the monitor is on.
                watch_clipboard(app.watch_clipboard(), creation.egui_ctx.clone());
                app
            };
            Ok(Box::new(app))
        }),
    )
}

/// FlashFXP "URL Clipboard Monitor": about once a second, while the
/// monitor is on, tells it what text the clipboard holds. It takes up the
/// addresses of sites and lets go of everything else. Ends with the
/// application.
fn watch_clipboard(mut feed: lightfxp_gui::clipboard::Feed, ctx: egui::Context) {
    let watching = move || {
        let mut clipboard: Option<arboard::Clipboard> = None;
        while feed.listened_to() {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !feed.wanted() {
                // Off: the clipboard is not touched at all.
                feed.rest();
                clipboard = None;
                continue;
            }
            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new().ok();
            }
            let text = clipboard
                .as_mut()
                .and_then(|clipboard| clipboard.get_text().ok());
            if feed.seen(text.as_deref()) {
                ctx.request_repaint();
            }
        }
    };
    // Without the thread there is no monitor, and everything else works.
    let _ = std::thread::Builder::new()
        .name("clipboard".to_owned())
        .spawn(watching);
}

/// Opens a web page with the system's browser.
fn open_page(address: &str) -> Result<(), String> {
    lightfxp_gui::edits::Opener::System.launch(std::path::Path::new(address))
}

/// The way of drawing a name on the command line stands for.
fn renderer(name: &str) -> Option<eframe::wgpu::Backends> {
    use eframe::wgpu::Backends;
    match name.to_ascii_lowercase().as_str() {
        "dx12" | "directx" | "d3d12" => Some(Backends::DX12),
        "vulkan" => Some(Backends::VULKAN),
        "metal" => Some(Backends::METAL),
        "gl" | "opengl" => Some(Backends::GL),
        _ => None,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderers_by_name() {
        use eframe::wgpu::Backends;
        assert_eq!(renderer("vulkan"), Some(Backends::VULKAN));
        assert_eq!(renderer("DX12"), Some(Backends::DX12));
        assert_eq!(renderer("OpenGL"), Some(Backends::GL));
        assert_eq!(renderer("gl"), Some(Backends::GL));
        assert_eq!(renderer("metal"), Some(Backends::METAL));
        assert_eq!(renderer("software"), None);
        assert_eq!(renderer(""), None);
    }
}

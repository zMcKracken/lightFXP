// SPDX-License-Identifier: GPL-3.0-or-later

//! Renders the interface without a window and writes PNG files to
//! `target/screenshots/`.
//!
//! These need a GPU (or a software Vulkan driver), so they are ignored by
//! default. Run them with:
//!
//! ```sh
//! cargo test -p lightfxp-gui --test screenshots -- --ignored
//! ```

#![allow(
    clippy::expect_used,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use lightfxp_gui::theme::Theme;
use lightfxp_gui::ui::site_manager::Section;
use lightfxp_gui::{App, Language};

const SIZE: egui::Vec2 = egui::vec2(1360.0, 840.0);

fn output_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots");
    std::fs::create_dir_all(&dir).expect("the screenshot directory can be created");
    dir
}

fn render(name: &str, mut app: App) {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui(move |ui| app.show(ui));
    // A few frames let auto-sized columns and panels settle.
    harness.run_steps(6);
    let image = harness.render().expect("the interface renders");
    image
        .save(output_dir().join(format!("{name}.png")))
        .expect("the screenshot can be written");
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_dark() {
    render("main-dark-en", App::demo(Language::English));
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_light_italian() {
    let mut app = App::demo(Language::Italian);
    app.theme = Theme::Light;
    render("main-light-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_russian() {
    render("main-dark-ru", App::demo(Language::Russian));
}

#[test]
#[ignore = "needs a GPU"]
fn site_manager_general() {
    let mut app = App::demo(Language::Italian);
    app.site_manager.open = true;
    render("site-manager-general-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn site_manager_option_search() {
    let mut app = App::demo(Language::English);
    app.site_manager.open = true;
    app.site_manager.selected = 3;
    app.site_manager.section = Section::Tls;
    app.site_manager.option_search = "mode".to_owned();
    render("site-manager-search-en", app);
}

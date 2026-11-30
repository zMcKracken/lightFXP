// SPDX-License-Identifier: GPL-3.0-or-later

//! Graphical client.
//!
//! The interface is a library so that it can be driven by tests without a
//! window: [`App::show`] draws the whole main window into any `egui::Ui`.

pub mod app;
pub mod bin;
pub mod caption;
pub mod clipboard;
pub mod demo;
pub mod edits;
pub mod format;
pub mod graph;
pub mod i18n;
pub mod icon;
pub mod live;
pub mod logfile;
pub mod model;
pub mod power;
pub mod profile;
pub mod sounds;
pub mod system_tray;
pub mod theme;
pub mod tray;
pub mod tree;
pub mod ui;
pub mod updates;
pub mod url;

pub use app::App;
pub use i18n::Language;

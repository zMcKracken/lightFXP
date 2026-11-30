// SPDX-License-Identifier: GPL-3.0-or-later

//! The tray of the system this runs on: the notification area of Windows,
//! the menu bar of macOS, the `StatusNotifierItem` protocol of Linux
//! desktops. Only the program a person runs is given this.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::tray::{Asked, Driver, Look};

/// An icon in the system's tray, there only while it is shown.
pub struct SystemTray {
    icon: Option<TrayIcon>,
    menu: Menu,
    show: MenuItem,
    quit: MenuItem,
    /// The picture: red, green, blue and opacity for each point, with its
    /// width and height.
    picture: (Vec<u8>, u32, u32),
    asked: Receiver<Asked>,
    /// Whether the system was found to have a tray, and when it was asked.
    host: Option<(bool, std::time::Instant)>,
}

/// How long the answer about the tray is believed: desktops start and
/// stop their bars while programs run.
const HOST_CHECK: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether something on this desktop shows tray icons: on Linux, whether
/// anyone answers to the name such icons are announced to.
#[cfg(target_os = "linux")]
fn host_present() -> bool {
    let asked = zbus::blocking::Connection::session().and_then(|bus| {
        bus.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &("org.kde.StatusNotifierWatcher"),
        )
    });
    asked
        .ok()
        .and_then(|answer| answer.body().deserialize::<bool>().ok())
        .unwrap_or(false)
}

/// Windows and macOS always have one.
#[cfg(not(target_os = "linux"))]
const fn host_present() -> bool {
    true
}

impl SystemTray {
    /// Gets ready to show an icon with this picture (a PNG). What the
    /// user asks of the icon wakes the window through `ctx`, also while
    /// the window is put away. `None` when the system has no way to have
    /// an icon, or the picture is no picture.
    #[must_use]
    pub fn new(ctx: &egui::Context, png: &[u8]) -> Option<Self> {
        let picture = eframe::icon_data::from_png_bytes(png).ok()?;
        let show = MenuItem::new("", true, None);
        let quit = MenuItem::new("", true, None);
        let menu = Menu::with_items(&[&show, &quit]).ok()?;
        let (asking, asked) = channel();
        Self::listen(ctx, asking, &show, &quit);
        Some(Self {
            icon: None,
            menu,
            show,
            quit,
            picture: (picture.rgba, picture.width, picture.height),
            asked,
            host: None,
        })
    }

    /// Passes on the clicks on the icon and the choices in its menu.
    fn listen(ctx: &egui::Context, asking: Sender<Asked>, show: &MenuItem, quit: &MenuItem) {
        let (wake, clicks) = (ctx.clone(), asking.clone());
        TrayIconEvent::set_event_handler(Some(move |event| {
            let clicked = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            );
            if clicked && clicks.send(Asked::Show).is_ok() {
                wake.request_repaint();
            }
        }));
        let (wake, show, quit) = (ctx.clone(), show.id().clone(), quit.id().clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let chosen = if event.id == show {
                Asked::Show
            } else if event.id == quit {
                Asked::Quit
            } else {
                return;
            };
            if asking.send(chosen).is_ok() {
                wake.request_repaint();
            }
        })));
    }
}

impl Driver for SystemTray {
    fn puts_windows_away(&self) -> bool {
        // A session with a Wayland display is one the window is on.
        let wayland = cfg!(target_os = "linux")
            && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty());
        !wayland
    }

    fn available(&mut self) -> bool {
        let now = std::time::Instant::now();
        match self.host {
            Some((present, asked)) if now.duration_since(asked) < HOST_CHECK => present,
            _ => {
                let present = host_present();
                self.host = Some((present, now));
                present
            }
        }
    }

    fn show(&mut self, look: Option<&Look>) {
        let Some(look) = look else {
            // Dropping it takes it out of the tray.
            self.icon = None;
            return;
        };
        self.show.set_text(&look.show);
        self.quit.set_text(&look.quit);
        if let Some(icon) = &self.icon {
            // A tooltip that cannot be set leaves the one that was there.
            let _ = icon.set_tooltip(Some(&look.tooltip));
            return;
        }
        let (pixels, width, height) = &self.picture;
        let Ok(picture) = Icon::from_rgba(pixels.clone(), *width, *height) else {
            return;
        };
        // A tray that will not have it leaves the program without one;
        // the window is then never put away (see `tray::Minimizer`).
        self.icon = TrayIconBuilder::new()
            .with_menu(Box::new(self.menu.clone()))
            .with_menu_on_left_click(false)
            .with_tooltip(&look.tooltip)
            .with_title("LightFXP")
            .with_icon(picture)
            .build()
            .ok();
    }

    fn asked(&mut self) -> Option<Asked> {
        self.asked.try_recv().ok()
    }
}

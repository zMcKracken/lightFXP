// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Tools > Calculate Server Space Used": how many files and
//! folders there are under a folder of a site, and how much they weigh,
//! as a whole and for each thing directly in that folder. The walk is the
//! engine's search, asked for everything.

use std::collections::BTreeMap;

use eframe::egui::{self, Align, Layout, RichText};
use egui_extras::{Column, TableBuilder};
use lightfxp_engine::search::{Criteria, Hit, Wanted};
use lightfxp_engine::service::PaneId;
use lightfxp_proto::EntryKind;

use crate::format;
use crate::i18n::I18n;
use crate::ui::search::Ended;

const ROW_HEIGHT: f32 = 22.0;

/// What was counted somewhere.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Files, and links, which are counted as the files they stand for.
    pub files: u64,
    /// Folders inside it.
    pub folders: u64,
    /// The sizes of the files, added up. A file whose size the listing
    /// does not say adds nothing.
    pub bytes: u64,
}

/// The window that counts the space used under a folder of a site.
#[derive(Debug, Clone)]
pub struct SpaceWindow {
    /// The pane whose site is looked at.
    pub pane: PaneId,
    /// The name of that site.
    pub site: String,
    /// FlashFXP "Start In".
    pub start_in: String,
    /// FlashFXP "Search Depth", as typed. Empty or zero for no limit.
    pub depth: String,
    /// FlashFXP "Do not follow folder links", inverted.
    pub follow_links: bool,
    /// Whether the count is in progress.
    pub running: bool,
    /// The folder being looked in.
    pub looking_in: String,
    /// The folder the count in progress, or the last one, started in.
    pub counted_from: String,
    /// Everything under that folder.
    pub total: Tally,
    /// The same for each thing directly in that folder, by its name. The
    /// files directly in it are under the empty name.
    pub parts: BTreeMap<String, Tally>,
    /// How the last count ended.
    pub ended: Option<Ended>,
    /// The message about something typed that cannot be used.
    pub problem: Option<&'static str>,
}

/// What the user did in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceAction {
    /// Asked to count.
    Start,
    /// Asked to stop counting.
    Stop,
    /// Closed the window.
    Close,
}

impl SpaceWindow {
    /// A window for the site of `pane`, starting in `folder`.
    #[must_use]
    pub fn new(pane: PaneId, site: &str, folder: &str) -> Self {
        Self {
            pane,
            site: site.to_owned(),
            start_in: folder.to_owned(),
            depth: String::new(),
            follow_links: false,
            running: false,
            looking_in: String::new(),
            counted_from: String::new(),
            total: Tally::default(),
            parts: BTreeMap::new(),
            ended: None,
            problem: None,
        }
    }

    /// What is typed, as a search for everything under the folder. The
    /// error is the key of the message that says what cannot be used.
    pub fn criteria(&self) -> Result<Criteria, &'static str> {
        let depth = match self.depth.trim() {
            "" => 0,
            typed => typed.parse().map_err(|_| "search-bad-number")?,
        };
        let start = self.start_in.trim();
        if start.is_empty() {
            return Err("space-no-folder");
        }
        Ok(Criteria {
            look_in: start.as_bytes().to_vec(),
            wanted: Wanted::All,
            depth,
            follow_links: self.follow_links,
            ..Criteria::default()
        })
    }

    /// Forgets the last count and gets ready for one from `folder`.
    pub fn begin(&mut self, folder: &str) {
        folder
            .trim_end_matches('/')
            .clone_into(&mut self.counted_from);
        self.total = Tally::default();
        self.parts.clear();
        self.ended = None;
        self.problem = None;
        self.looking_in.clear();
        self.running = true;
    }

    /// Adds what was found in one folder to the count.
    pub fn count(&mut self, hits: &[Hit]) {
        for hit in hits {
            let folder = String::from_utf8_lossy(&hit.folder);
            let name = String::from_utf8_lossy(&hit.entry.name);
            // What it is under, directly in the folder counted from: the
            // first name of its path after that folder, or itself.
            let below = folder
                .strip_prefix(self.counted_from.as_str())
                .unwrap_or(&folder)
                .trim_matches('/');
            let is_folder = hit.entry.kind == EntryKind::Directory;
            let part = match below.split('/').next().filter(|first| !first.is_empty()) {
                Some(first) => first.to_owned(),
                None if is_folder => name.clone().into_owned(),
                None => String::new(),
            };
            let directly_here = below.is_empty();
            let part = self.parts.entry(part).or_default();
            if is_folder {
                self.total.folders += 1;
                // A folder directly here is a line of its own, not
                // something inside itself.
                if !directly_here {
                    part.folders += 1;
                }
            } else {
                let size = hit.entry.size.unwrap_or(0);
                self.total.files += 1;
                self.total.bytes = self.total.bytes.saturating_add(size);
                part.files += 1;
                part.bytes = part.bytes.saturating_add(size);
            }
        }
    }

    /// The parts, heaviest first, then by name.
    #[must_use]
    pub fn heaviest_first(&self) -> Vec<(&str, Tally)> {
        let mut parts: Vec<(&str, Tally)> = self
            .parts
            .iter()
            .map(|(name, tally)| (name.as_str(), *tally))
            .collect();
        parts.sort_by(|one, other| other.1.bytes.cmp(&one.1.bytes).then(one.0.cmp(other.0)));
        parts
    }
}

/// Draws the window and returns what the user did in it.
pub fn show(
    ctx: &egui::Context,
    window: &mut SpaceWindow,
    i18n: &I18n,
    display: format::Display,
) -> Vec<SpaceAction> {
    let mut actions = Vec::new();
    let mut open = true;
    egui::Window::new(i18n.t("space-title"))
        .open(&mut open)
        .collapsible(false)
        .default_width(560.0)
        .default_height(420.0)
        .show(ctx, |ui| {
            ui.weak(i18n.t_with("search-site", &[("site", window.site.clone().into())]));
            ui.add_space(4.0);
            let mut entered = false;
            ui.horizontal(|ui| {
                let label = ui.label(i18n.t("space-start-in")).id;
                let field = ui
                    .add(egui::TextEdit::singleline(&mut window.start_in).desired_width(300.0))
                    .labelled_by(label);
                entered |=
                    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            });
            ui.horizontal(|ui| {
                let label = ui.label(i18n.t("search-depth")).id;
                ui.add(egui::TextEdit::singleline(&mut window.depth).desired_width(60.0))
                    .labelled_by(label);
                ui.checkbox(&mut window.follow_links, i18n.t("search-follow-links"));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if window.running {
                    if ui.button(i18n.t("search-stop")).clicked() {
                        actions.push(SpaceAction::Stop);
                    }
                    ui.spinner();
                    ui.add(
                        egui::Label::new(i18n.t_with(
                            "search-looking",
                            &[("folder", window.looking_in.clone().into())],
                        ))
                        .truncate(),
                    );
                } else {
                    if ui.button(i18n.t("space-calculate")).clicked() || entered {
                        actions.push(SpaceAction::Start);
                    }
                    if let Some(problem) = window.problem {
                        ui.colored_label(ui.visuals().error_fg_color, i18n.t(problem));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(i18n.t("action-close")).clicked() {
                        actions.push(SpaceAction::Close);
                    }
                });
            });
            ui.separator();
            // The total is shown as it grows, and when it is final.
            if window.running || window.ended.is_some() {
                let total = i18n.t_with(
                    "space-total",
                    &[
                        ("files", window.total.files.into()),
                        ("folders", window.total.folders.into()),
                        ("size", display.size(window.total.bytes).into()),
                    ],
                );
                ui.label(RichText::new(total).strong());
                if let Some(ended) = window.ended {
                    if ended.stopped {
                        ui.colored_label(ui.visuals().warn_fg_color, i18n.t("space-stopped"));
                    }
                    if ended.unreadable > 0 {
                        ui.weak(
                            i18n.t_with("search-unreadable", &[("count", ended.unreadable.into())]),
                        );
                    }
                }
                ui.add_space(4.0);
            }
            parts(ui, window, i18n, display);
        });
    if !open {
        actions.push(SpaceAction::Close);
    }
    actions
}

fn parts(ui: &mut egui::Ui, window: &SpaceWindow, i18n: &I18n, display: format::Display) {
    let rows = window.heaviest_first();
    TableBuilder::new(ui)
        .id_salt("space-parts")
        .striped(true)
        .resizable(true)
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().at_least(180.0).clip(true))
        .column(Column::auto().at_least(70.0))
        .column(Column::auto().at_least(70.0))
        .column(Column::auto().at_least(90.0))
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .header(ROW_HEIGHT, |mut header| {
            for key in [
                "column-name",
                "space-column-files",
                "space-column-folders",
                "column-size",
            ] {
                header.col(|ui| {
                    ui.strong(i18n.t(key));
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, rows.len(), |mut row| {
                let Some((name, tally)) = rows.get(row.index()) else {
                    return;
                };
                row.col(|ui| {
                    if name.is_empty() {
                        ui.weak(i18n.t("space-files-here"));
                    } else {
                        ui.add(egui::Label::new(*name).truncate());
                    }
                });
                for count in [tally.files, tally.folders] {
                    row.col(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(count.to_string());
                        });
                    });
                }
                row.col(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(display.size(tally.bytes));
                    });
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use lightfxp_proto::Entry;

    use super::*;

    fn file(folder: &str, name: &str, size: Option<u64>) -> Hit {
        let mut entry = Entry::new(name.as_bytes().to_vec(), EntryKind::File);
        entry.size = size;
        Hit {
            folder: folder.as_bytes().to_vec(),
            entry,
        }
    }

    fn folder(inside: &str, name: &str) -> Hit {
        Hit {
            folder: inside.as_bytes().to_vec(),
            entry: Entry::new(name.as_bytes().to_vec(), EntryKind::Directory),
        }
    }

    fn window() -> SpaceWindow {
        SpaceWindow::new(PaneId::Right, "The box", "/site/incoming")
    }

    #[test]
    fn what_is_typed_is_a_search_for_everything_under_the_folder() {
        let mut typed = window();
        assert_eq!(
            typed.criteria(),
            Ok(Criteria {
                look_in: b"/site/incoming".to_vec(),
                wanted: Wanted::All,
                ..Criteria::default()
            })
        );
        typed.depth = " 3 ".to_owned();
        typed.follow_links = true;
        typed.start_in = " /site ".to_owned();
        let asked = typed.criteria().unwrap();
        assert_eq!((asked.depth, asked.follow_links), (3, true));
        assert_eq!(asked.look_in, b"/site");
        typed.depth = "deep".to_owned();
        assert_eq!(typed.criteria(), Err("search-bad-number"));
        typed.depth.clear();
        typed.start_in = "  ".to_owned();
        assert_eq!(typed.criteria(), Err("space-no-folder"));
    }

    #[test]
    fn everything_is_counted_once_and_under_what_it_is_in() {
        let mut counted = window();
        counted.begin("/site/incoming/");
        assert_eq!(counted.counted_from, "/site/incoming");
        // As the engine reports them: one folder's entries at a time.
        counted.count(&[
            file("/site/incoming", "readme.nfo", Some(100)),
            folder("/site/incoming", "Demo"),
            folder("/site/incoming", "Empty"),
        ]);
        counted.count(&[
            file("/site/incoming/Demo", "demo.r00", Some(5000)),
            file("/site/incoming/Demo", "demo.nfo", Some(50)),
            folder("/site/incoming/Demo", "Sample"),
        ]);
        counted.count(&[
            file("/site/incoming/Demo/Sample", "sample.mkv", Some(700)),
            // A size the listing does not say adds a file and no bytes.
            file("/site/incoming/Demo/Sample", "unknown", None),
        ]);
        assert_eq!(
            counted.total,
            Tally {
                files: 5,
                folders: 3,
                bytes: 5850
            }
        );
        assert_eq!(
            counted.heaviest_first(),
            [
                (
                    "Demo",
                    Tally {
                        files: 4,
                        folders: 1,
                        bytes: 5750
                    }
                ),
                (
                    "",
                    Tally {
                        files: 1,
                        folders: 0,
                        bytes: 100
                    }
                ),
                ("Empty", Tally::default()),
            ],
            "heaviest first; the files directly in the folder are a line of their own"
        );
        // The parts add up to the whole, but for the folders directly in
        // the folder, which are lines and not contents.
        let parts = counted.heaviest_first();
        assert_eq!(
            parts.iter().map(|(_, tally)| tally.bytes).sum::<u64>(),
            counted.total.bytes
        );
        assert_eq!(
            parts.iter().map(|(_, tally)| tally.files).sum::<u64>(),
            counted.total.files
        );

        // Another count starts from nothing.
        counted.begin("/");
        assert_eq!(counted.total, Tally::default());
        assert!(counted.parts.is_empty() && counted.running);
        // From the top of the site: the first name of the path is the part.
        counted.count(&[folder("/", "a"), file("/", "top", Some(1))]);
        counted.count(&[file("/a/b", "deep", Some(2))]);
        assert_eq!(counted.parts.get("a").map(|tally| tally.bytes), Some(2));
        assert_eq!(counted.parts.get("").map(|tally| tally.bytes), Some(1));
    }
}

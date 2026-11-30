// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Tools > Server File Search": the window that says what to
//! look for on a site and shows what was found.

use std::collections::BTreeSet;

use eframe::egui::{self, Align, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use lightfxp_engine::search::{Criteria, Hit, Wanted, parse_day};
use lightfxp_engine::service::PaneId;
use lightfxp_proto::EntryKind;

use crate::format;
use crate::i18n::I18n;
use crate::live;

const ROW_HEIGHT: f32 = 22.0;

/// FlashFXP "Date": when what is looked for was last changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Dates {
    /// Whenever.
    #[default]
    All,
    /// In the last so many days.
    LastDays,
    /// In the last so many months.
    LastMonths,
    /// Between two days, both included.
    Between,
}

/// How a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ended {
    /// Folders looked in.
    pub folders: usize,
    /// Entries found.
    pub found: usize,
    /// Folders that could not be listed.
    pub unreadable: usize,
    /// Whether it was stopped before it had looked everywhere.
    pub stopped: bool,
}

/// The search window: what is typed in it, and what was found.
#[derive(Debug, Clone)]
pub struct SearchWindow {
    /// The pane whose site is searched.
    pub pane: PaneId,
    /// The name of that site.
    pub site: String,
    /// FlashFXP "Name".
    pub name: String,
    /// FlashFXP "Look in".
    pub look_in: String,
    /// FlashFXP "Type".
    pub wanted: Wanted,
    /// FlashFXP "Size at least", in KB, as typed.
    pub at_least_kb: String,
    /// FlashFXP "Size at most", in KB, as typed.
    pub at_most_kb: String,
    /// FlashFXP "Search Depth", as typed. Empty or zero for no limit.
    pub depth: String,
    /// FlashFXP "Do not follow folder links", inverted.
    pub follow_links: bool,
    /// FlashFXP "Date".
    pub dates: Dates,
    /// How many days back, as typed.
    pub days: String,
    /// How many months back, as typed.
    pub months: String,
    /// The first day of the range, as `YYYY-MM-DD`.
    pub from: String,
    /// The last day of the range, as `YYYY-MM-DD`.
    pub to: String,
    /// What was found so far.
    pub hits: Vec<Hit>,
    /// The rows selected among what was found.
    pub selected: BTreeSet<usize>,
    /// Whether a search is in progress.
    pub running: bool,
    /// The folder being looked in.
    pub looking_in: String,
    /// How the last search ended.
    pub ended: Option<Ended>,
    /// The message about something typed that cannot be used.
    pub problem: Option<&'static str>,
}

/// What the user did in the search window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAction {
    /// Asked to search.
    Start,
    /// Asked to stop searching.
    Stop,
    /// Closed the window.
    Close,
    /// Asked to queue what is selected.
    Queue,
    /// Asked to transfer what is selected.
    Transfer,
    /// Asked to see, in the pane, the folder of this result.
    GoTo(usize),
}

impl SearchWindow {
    /// A window for the site of `pane`, starting in the folder it shows.
    #[must_use]
    pub fn new(pane: PaneId, site: &str, folder: &str) -> Self {
        Self {
            pane,
            site: site.to_owned(),
            name: String::new(),
            look_in: folder.to_owned(),
            wanted: Wanted::All,
            at_least_kb: String::new(),
            at_most_kb: String::new(),
            depth: String::new(),
            follow_links: false,
            dates: Dates::All,
            days: "7".to_owned(),
            months: "1".to_owned(),
            from: String::new(),
            to: String::new(),
            hits: Vec::new(),
            selected: BTreeSet::new(),
            running: false,
            looking_in: String::new(),
            ended: None,
            problem: None,
        }
    }

    /// What is typed, as something to search for. `now` is the present
    /// moment in seconds since 1970 UTC. The error is the key of the
    /// message that says what cannot be used.
    pub fn criteria(&self, now: i64) -> Result<Criteria, &'static str> {
        const DAY: i64 = 86_400;
        let number = |text: &str| -> Result<Option<u64>, &'static str> {
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            text.parse().map(Some).map_err(|_| "search-bad-number")
        };
        let kilobytes =
            |text: &str| Ok::<_, &'static str>(number(text)?.map(|kb| kb.saturating_mul(1024)));
        let back = |text: &str, days_each: i64| -> Result<Option<i64>, &'static str> {
            let count = number(text)?.ok_or("search-bad-number")?;
            let count = i64::try_from(count).map_err(|_| "search-bad-number")?;
            Ok(Some(
                now.saturating_sub(count.saturating_mul(days_each * DAY)),
            ))
        };
        let (not_before, before) = match self.dates {
            Dates::All => (None, None),
            Dates::LastDays => (back(&self.days, 1)?, None),
            // A month, here, is thirty days.
            Dates::LastMonths => (back(&self.months, 30)?, None),
            Dates::Between => {
                let day = |text: &str| -> Result<Option<i64>, &'static str> {
                    if text.trim().is_empty() {
                        return Ok(None);
                    }
                    parse_day(text).map(Some).ok_or("search-bad-date")
                };
                // The last day is part of the range to its last second.
                (day(&self.from)?, day(&self.to)?.map(|start| start + DAY))
            }
        };
        let depth = number(&self.depth)?.unwrap_or(0);
        Ok(Criteria {
            name: self.name.trim().to_owned(),
            look_in: self.look_in.trim().as_bytes().to_vec(),
            wanted: self.wanted,
            at_least: kilobytes(&self.at_least_kb)?,
            at_most: kilobytes(&self.at_most_kb)?,
            depth: u32::try_from(depth).map_err(|_| "search-bad-number")?,
            follow_links: self.follow_links,
            not_before,
            before,
        })
    }

    /// What is selected among the results; all of them if nothing is.
    #[must_use]
    pub fn chosen(&self) -> Vec<Hit> {
        if self.selected.is_empty() {
            return self.hits.clone();
        }
        self.selected
            .iter()
            .filter_map(|index| self.hits.get(*index))
            .cloned()
            .collect()
    }
}

/// Draws the window and returns what the user did in it.
#[expect(clippy::too_many_lines, reason = "the form, then the results")]
pub fn show(
    ctx: &egui::Context,
    window: &mut SearchWindow,
    i18n: &I18n,
    display: format::Display,
) -> Vec<SearchAction> {
    let mut actions = Vec::new();
    let mut open = true;
    egui::Window::new(i18n.t("search-title"))
        .open(&mut open)
        .collapsible(false)
        .default_width(720.0)
        .default_height(520.0)
        .show(ctx, |ui| {
            ui.weak(i18n.t_with("search-site", &[("site", window.site.clone().into())]));
            ui.add_space(4.0);
            let mut entered = false;
            egui::Grid::new("search-form")
                .num_columns(4)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    let mut field =
                        |ui: &mut egui::Ui, key: &str, text: &mut String, width: f32| {
                            let label = ui.label(i18n.t(key)).id;
                            let response = ui
                                .add(egui::TextEdit::singleline(text).desired_width(width))
                                .labelled_by(label);
                            entered |= response.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        };
                    field(ui, "search-name", &mut window.name, 240.0);
                    field(ui, "search-look-in", &mut window.look_in, 240.0);
                    ui.end_row();

                    let kind = ui.label(i18n.t("search-type")).id;
                    let kinds = [
                        (Wanted::All, "search-type-all"),
                        (Wanted::Files, "search-type-files"),
                        (Wanted::Folders, "search-type-folders"),
                    ];
                    let current = kinds
                        .iter()
                        .find(|(wanted, _)| *wanted == window.wanted)
                        .map_or("", |(_, key)| key);
                    egui::ComboBox::from_id_salt("search-type")
                        .selected_text(i18n.t(current))
                        .show_ui(ui, |ui| {
                            for (wanted, key) in kinds {
                                ui.selectable_value(&mut window.wanted, wanted, i18n.t(key));
                            }
                        })
                        .response
                        .labelled_by(kind);
                    field(ui, "search-depth", &mut window.depth, 60.0);
                    ui.end_row();

                    field(ui, "search-size-least", &mut window.at_least_kb, 90.0);
                    field(ui, "search-size-most", &mut window.at_most_kb, 90.0);
                    ui.end_row();
                });
            ui.checkbox(&mut window.follow_links, i18n.t("search-follow-links"));

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(i18n.t("search-date"));
                ui.radio_value(&mut window.dates, Dates::All, i18n.t("search-date-all"));
                let days = ui
                    .radio_value(
                        &mut window.dates,
                        Dates::LastDays,
                        i18n.t("search-date-days"),
                    )
                    .id;
                ui.add_enabled(
                    window.dates == Dates::LastDays,
                    egui::TextEdit::singleline(&mut window.days).desired_width(36.0),
                )
                .labelled_by(days);
                let months = ui
                    .radio_value(
                        &mut window.dates,
                        Dates::LastMonths,
                        i18n.t("search-date-months"),
                    )
                    .id;
                ui.add_enabled(
                    window.dates == Dates::LastMonths,
                    egui::TextEdit::singleline(&mut window.months).desired_width(36.0),
                )
                .labelled_by(months);
            });
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(
                    &mut window.dates,
                    Dates::Between,
                    i18n.t("search-date-between"),
                );
                let between = window.dates == Dates::Between;
                let from = ui.label(i18n.t("search-date-from")).id;
                ui.add_enabled(
                    between,
                    egui::TextEdit::singleline(&mut window.from)
                        .hint_text("2026-01-31")
                        .desired_width(90.0),
                )
                .labelled_by(from);
                let to = ui.label(i18n.t("search-date-to")).id;
                ui.add_enabled(
                    between,
                    egui::TextEdit::singleline(&mut window.to)
                        .hint_text("2026-12-31")
                        .desired_width(90.0),
                )
                .labelled_by(to);
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if window.running {
                    if ui.button(i18n.t("search-stop")).clicked() {
                        actions.push(SearchAction::Stop);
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
                    if ui.button(i18n.t("search-start")).clicked() || entered {
                        actions.push(SearchAction::Start);
                    }
                    if let Some(problem) = window.problem {
                        ui.colored_label(ui.visuals().error_fg_color, i18n.t(problem));
                    } else if let Some(ended) = window.ended {
                        let key = if ended.stopped {
                            "search-ended-stopped"
                        } else {
                            "search-ended"
                        };
                        ui.label(i18n.t_with(
                            key,
                            &[
                                ("found", ended.found.into()),
                                ("folders", ended.folders.into()),
                            ],
                        ));
                        if ended.unreadable > 0 {
                            ui.weak(i18n.t_with(
                                "search-unreadable",
                                &[("count", ended.unreadable.into())],
                            ));
                        }
                    }
                }
            });
            ui.separator();

            // What to do with what was found, above the list of it.
            ui.horizontal(|ui| {
                let any = !window.hits.is_empty();
                if ui
                    .add_enabled(any, egui::Button::new(i18n.t("action-transfer")))
                    .clicked()
                {
                    actions.push(SearchAction::Transfer);
                }
                if ui
                    .add_enabled(any, egui::Button::new(i18n.t("action-queue")))
                    .clicked()
                {
                    actions.push(SearchAction::Queue);
                }
                let one = window.selected.iter().next().copied();
                let only_one = window.selected.len() == 1;
                if ui
                    .add_enabled(only_one, egui::Button::new(i18n.t("search-go-to")))
                    .clicked()
                    && let Some(index) = one
                {
                    actions.push(SearchAction::GoTo(index));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(i18n.t("action-close")).clicked() {
                        actions.push(SearchAction::Close);
                    }
                });
            });
            ui.add_space(4.0);
            results(ui, window, i18n, display, &mut actions);
        });
    if !open {
        actions.push(SearchAction::Close);
    }
    actions
}

fn results(
    ui: &mut egui::Ui,
    window: &mut SearchWindow,
    i18n: &I18n,
    display: format::Display,
    actions: &mut Vec<SearchAction>,
) {
    let mut clicked = None;
    let mut opened = None;
    let hits = &window.hits;
    let selected = &window.selected;
    TableBuilder::new(ui)
        .id_salt("search-results")
        .striped(true)
        .resizable(true)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::initial(220.0).at_least(120.0).clip(true))
        .column(Column::remainder().at_least(160.0).clip(true))
        .column(Column::auto().at_least(70.0))
        .column(Column::auto().at_least(120.0))
        .min_scrolled_height(0.0)
        .auto_shrink([false, false])
        .header(ROW_HEIGHT, |mut header| {
            for key in [
                "column-name",
                "search-column-folder",
                "column-size",
                "column-modified",
            ] {
                header.col(|ui| {
                    ui.strong(i18n.t(key));
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT, hits.len(), |mut row| {
                let index = row.index();
                let Some(hit) = hits.get(index) else {
                    return;
                };
                row.set_selected(selected.contains(&index));
                let shown = live::row(&hit.entry);
                row.col(|ui| {
                    let name = RichText::new(&shown.name);
                    let name = if hit.entry.kind == EntryKind::Directory {
                        name.strong()
                    } else {
                        name
                    };
                    ui.add(egui::Label::new(name).truncate().selectable(false));
                });
                row.col(|ui| {
                    ui.add(
                        egui::Label::new(String::from_utf8_lossy(&hit.folder))
                            .truncate()
                            .selectable(false),
                    );
                });
                row.col(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(size) = shown.size {
                            ui.add(egui::Label::new(display.size(size)).selectable(false));
                        }
                    });
                });
                row.col(|ui| {
                    ui.add(egui::Label::new(&shown.modified).selectable(false));
                });
                let response = row.response();
                if response.double_clicked() {
                    opened = Some(index);
                } else if response.clicked() {
                    clicked = Some(index);
                }
            });
        });
    if let Some(index) = opened {
        actions.push(SearchAction::GoTo(index));
    }
    if let Some(index) = clicked {
        let additive = ui.input(|input| input.modifiers.command || input.modifiers.shift);
        if !additive {
            window.selected.clear();
        }
        if !window.selected.remove(&index) {
            window.selected.insert(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn window() -> SearchWindow {
        SearchWindow::new(PaneId::Right, "The box", "/site")
    }

    #[test]
    fn what_is_typed_becomes_what_is_looked_for() {
        // Nothing typed: everything under the folder the pane shows.
        assert_eq!(
            window().criteria(NOW),
            Ok(Criteria {
                look_in: b"/site".to_vec(),
                ..Criteria::default()
            })
        );
        let mut typed = window();
        typed.name = " *.nfo ; sample ".to_owned();
        typed.look_in = " /site/incoming ".to_owned();
        typed.wanted = Wanted::Files;
        typed.at_least_kb = "1".to_owned();
        typed.at_most_kb = " 2048 ".to_owned();
        typed.depth = "3".to_owned();
        typed.follow_links = true;
        assert_eq!(
            typed.criteria(NOW),
            Ok(Criteria {
                name: "*.nfo ; sample".to_owned(),
                look_in: b"/site/incoming".to_vec(),
                wanted: Wanted::Files,
                at_least: Some(1024),
                at_most: Some(2048 * 1024),
                depth: 3,
                follow_links: true,
                not_before: None,
                before: None,
            })
        );
    }

    #[test]
    fn the_dates_typed_become_moments_and_the_last_day_counts_whole() {
        let mut typed = window();
        typed.dates = Dates::LastDays;
        typed.days = "7".to_owned();
        let found = typed.criteria(NOW).unwrap();
        assert_eq!(
            (found.not_before, found.before),
            (Some(NOW - 7 * 86_400), None)
        );

        typed.dates = Dates::LastMonths;
        typed.months = "2".to_owned();
        assert_eq!(
            typed.criteria(NOW).unwrap().not_before,
            Some(NOW - 60 * 86_400)
        );

        typed.dates = Dates::Between;
        typed.from = "1970-01-02".to_owned();
        typed.to = "1970-01-03".to_owned();
        let found = typed.criteria(NOW).unwrap();
        assert_eq!(
            (found.not_before, found.before),
            (Some(86_400), Some(3 * 86_400))
        );
        // One end may be left open.
        typed.from.clear();
        let found = typed.criteria(NOW).unwrap();
        assert_eq!((found.not_before, found.before), (None, Some(3 * 86_400)));
        // What is typed for a choice not taken does not matter.
        typed.dates = Dates::All;
        typed.to = "not a date".to_owned();
        typed.days = "many".to_owned();
        assert!(typed.criteria(NOW).is_ok());
    }

    #[test]
    fn what_cannot_be_used_is_said_and_nothing_is_searched() {
        let wrong = |change: fn(&mut SearchWindow)| {
            let mut typed = window();
            change(&mut typed);
            typed.criteria(NOW)
        };
        assert_eq!(
            wrong(|w| w.at_least_kb = "big".to_owned()),
            Err("search-bad-number")
        );
        assert_eq!(
            wrong(|w| w.at_most_kb = "-1".to_owned()),
            Err("search-bad-number")
        );
        assert_eq!(
            wrong(|w| w.depth = "1.5".to_owned()),
            Err("search-bad-number")
        );
        assert_eq!(
            wrong(|w| w.depth = "99999999999".to_owned()),
            Err("search-bad-number")
        );
        assert_eq!(
            wrong(|w| {
                w.dates = Dates::LastDays;
                w.days = String::new();
            }),
            Err("search-bad-number")
        );
        assert_eq!(
            wrong(|w| {
                w.dates = Dates::Between;
                w.from = "31/01/2026".to_owned();
            }),
            Err("search-bad-date")
        );
        assert_eq!(
            wrong(|w| {
                w.dates = Dates::Between;
                w.to = "2026-02-30".to_owned();
            }),
            Err("search-bad-date")
        );
    }

    #[test]
    fn what_is_acted_upon_is_the_selection_or_everything() {
        let hit = |name: &str| Hit {
            folder: b"/site".to_vec(),
            entry: lightfxp_proto::Entry::new(name.as_bytes().to_vec(), EntryKind::File),
        };
        let mut found = window();
        found.hits = vec![hit("a"), hit("b"), hit("c")];
        assert_eq!(found.chosen().len(), 3);
        found.selected = [2, 0].into();
        let names: Vec<_> = found
            .chosen()
            .into_iter()
            .map(|hit| hit.entry.name)
            .collect();
        assert_eq!(names, [b"a".to_vec(), b"c".to_vec()]);
    }
}

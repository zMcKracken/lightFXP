// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Queue > Schedule At..": the window that says when the queue
//! is to start by itself. Dates and times are typed and shown as this
//! computer's clock has them.

use eframe::egui;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use lightfxp_config::choices::OnComplete;
use lightfxp_engine::Schedule;

use crate::i18n::I18n;

/// What can happen at the end of a scheduled run, and the key of its name.
const ENDINGS: [(OnComplete, &str); 7] = [
    (OnComplete::Idle, "choice-idle"),
    (OnComplete::Disconnect, "choice-disconnect"),
    (OnComplete::Quit, "choice-quit"),
    (OnComplete::ShutDown, "choice-shut-down"),
    (OnComplete::LogOff, "choice-log-off"),
    (OnComplete::Hibernate, "choice-hibernate"),
    (OnComplete::Sleep, "choice-sleep"),
];

/// The key of the name of an ending.
#[must_use]
pub fn ending_key(ending: OnComplete) -> &'static str {
    ENDINGS
        .iter()
        .find(|(known, _)| *known == ending)
        .map_or("choice-idle", |(_, key)| key)
}

/// The schedule window: what is typed in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleWindow {
    /// FlashFXP "Start on": the day, as `YYYY-MM-DD`.
    pub date: String,
    /// And the time of day, as `HH:MM`.
    pub time: String,
    /// FlashFXP "On Transfer Complete" for that run. `None` leaves it to
    /// the preferences.
    pub on_complete: Option<OnComplete>,
    /// FlashFXP "Stop Queue if not completed by".
    pub stop: bool,
    /// The day to stop on.
    pub stop_date: String,
    /// The time of day to stop at.
    pub stop_time: String,
    /// The message about something typed that cannot be used.
    pub problem: Option<&'static str>,
}

/// What the user did in the schedule window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleAction {
    /// Asked for the queue to start as typed.
    Set,
    /// Asked for the schedule in force to be forgotten.
    Remove,
    /// Closed the window.
    Close,
}

/// A day and a time of day on this computer's clock, as seconds since 1970
/// UTC. `None` for what is not a date and a time.
#[must_use]
pub fn moment(date: &str, time: &str) -> Option<u64> {
    let typed = format!("{} {}", date.trim(), time.trim());
    let civil = DateTime::strptime("%Y-%m-%d %H:%M", &typed).ok()?;
    let here = civil.to_zoned_datetime(TimeZone::system()).ok()?;
    u64::try_from(here.timestamp().as_second()).ok()
}

/// A moment as the day and the time of day this computer's clock shows.
#[must_use]
pub fn written(moment: u64) -> (String, String) {
    let here = i64::try_from(moment)
        .ok()
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .map(|moment| moment.to_zoned_datetime(TimeZone::system()));
    here.map_or_else(
        || (String::new(), String::new()),
        |here| {
            (
                here.strftime("%Y-%m-%d").to_string(),
                here.strftime("%H:%M").to_string(),
            )
        },
    )
}

impl ScheduleWindow {
    /// A window that proposes a start ten minutes from `now`, and a stop
    /// an hour after that if one is asked for.
    #[must_use]
    pub fn new(now: u64) -> Self {
        // On the minute: seconds cannot be typed.
        let start = (now + 600) / 60 * 60;
        let (date, time) = written(start);
        let (stop_date, stop_time) = written(start + 3600);
        Self {
            date,
            time,
            on_complete: None,
            stop: false,
            stop_date,
            stop_time,
            problem: None,
        }
    }

    /// What is typed, as a schedule. The error is the key of the message
    /// that says what cannot be used.
    pub fn schedule(&self) -> Result<Schedule, &'static str> {
        let start = moment(&self.date, &self.time).ok_or("schedule-bad-moment")?;
        let stop_by = if self.stop {
            let end = moment(&self.stop_date, &self.stop_time).ok_or("schedule-bad-moment")?;
            if end <= start {
                return Err("schedule-stop-before-start");
            }
            Some(end)
        } else {
            None
        };
        Ok(Schedule {
            start,
            stop_by,
            on_complete: self.on_complete,
        })
    }
}

/// Draws the window and returns what the user did in it. `in_force` is the
/// schedule the engine is waiting on, if any.
#[expect(
    clippy::too_many_lines,
    reason = "the form, what is in force, the buttons"
)]
pub fn show(
    ctx: &egui::Context,
    window: &mut ScheduleWindow,
    in_force: Option<&Schedule>,
    i18n: &I18n,
) -> Vec<ScheduleAction> {
    let mut actions = Vec::new();
    let mut open = true;
    egui::Window::new(i18n.t("schedule-title"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.weak(i18n.t("schedule-about"));
            ui.add_space(6.0);
            let moment_fields = |ui: &mut egui::Ui,
                                 label: egui::Id,
                                 enabled: bool,
                                 date: &mut String,
                                 time: &mut String| {
                ui.add_enabled(
                    enabled,
                    egui::TextEdit::singleline(date)
                        .hint_text("2026-12-31")
                        .desired_width(96.0),
                )
                .labelled_by(label);
                let at = ui.label(i18n.t("schedule-at")).id;
                ui.add_enabled(
                    enabled,
                    egui::TextEdit::singleline(time)
                        .hint_text("23:30")
                        .desired_width(52.0),
                )
                .labelled_by(at);
            };
            ui.horizontal(|ui| {
                let label = ui.label(i18n.t("schedule-start")).id;
                moment_fields(ui, label, true, &mut window.date, &mut window.time);
            });
            ui.horizontal(|ui| {
                let label = ui.label(i18n.t("schedule-on-complete")).id;
                let current = match window.on_complete {
                    None => i18n.t("schedule-as-preferences"),
                    Some(chosen) => ENDINGS
                        .iter()
                        .find(|(ending, _)| *ending == chosen)
                        .map_or_else(String::new, |(_, key)| i18n.t(key)),
                };
                egui::ComboBox::from_id_salt("schedule-on-complete")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut window.on_complete,
                            None,
                            i18n.t("schedule-as-preferences"),
                        );
                        for (ending, key) in ENDINGS {
                            ui.selectable_value(&mut window.on_complete, Some(ending), i18n.t(key));
                        }
                    })
                    .response
                    .labelled_by(label);
            });
            ui.horizontal(|ui| {
                let label = ui.checkbox(&mut window.stop, i18n.t("schedule-stop")).id;
                moment_fields(
                    ui,
                    label,
                    window.stop,
                    &mut window.stop_date,
                    &mut window.stop_time,
                );
            });
            ui.add_space(6.0);
            if let Some(problem) = window.problem {
                ui.colored_label(ui.visuals().error_fg_color, i18n.t(problem));
            } else if let Some(schedule) = in_force {
                let (date, time) = written(schedule.start);
                ui.strong(i18n.t_with(
                    "schedule-in-force",
                    &[("date", date.into()), ("time", time.into())],
                ));
                if let Some(end) = schedule.stop_by {
                    let (date, time) = written(end);
                    ui.label(i18n.t_with(
                        "schedule-in-force-stop",
                        &[("date", date.into()), ("time", time.into())],
                    ));
                }
            } else {
                ui.weak(i18n.t("schedule-none"));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(i18n.t("schedule-set")).clicked() {
                    actions.push(ScheduleAction::Set);
                }
                if ui
                    .add_enabled(
                        in_force.is_some(),
                        egui::Button::new(i18n.t("schedule-remove")),
                    )
                    .clicked()
                {
                    actions.push(ScheduleAction::Remove);
                }
                if ui.button(i18n.t("action-close")).clicked() {
                    actions.push(ScheduleAction::Close);
                }
            });
        });
    if !open {
        actions.push(ScheduleAction::Close);
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_written_and_read_back_on_this_computers_clock() {
        // Whatever the time zone of the machine running the test.
        for seconds in [1_800_000_000_u64, 1_795_983_060, 1_700_000_040] {
            let on_the_minute = seconds / 60 * 60;
            let (date, time) = written(on_the_minute);
            assert_eq!(date.len(), 10, "{date}");
            assert_eq!(time.len(), 5, "{time}");
            assert_eq!(moment(&date, &time), Some(on_the_minute), "{date} {time}");
        }
        // An hour later on the clock is an hour later.
        let noon = moment("2026-11-30", "12:00").unwrap();
        assert_eq!(moment("2026-11-30", "13:00"), Some(noon + 3600));
        assert_eq!(moment(" 2026-11-30 ", " 12:00 "), Some(noon));
        for (date, time) in [
            ("", ""),
            ("2026-11-30", ""),
            ("30/11/2026", "12:00"),
            ("2026-02-30", "12:00"),
            ("2026-11-30", "25:00"),
            ("2026-11-30", "noon"),
        ] {
            assert_eq!(moment(date, time), None, "{date} {time}");
        }
    }

    #[test]
    fn what_is_typed_becomes_a_schedule_or_is_said_to_be_wrong() {
        let now = moment("2026-11-30", "12:03").unwrap() + 17;
        let mut window = ScheduleWindow::new(now);
        // Proposed: ten minutes from now, on the minute; no stop.
        assert_eq!(
            (window.date.as_str(), window.time.as_str()),
            ("2026-11-30", "12:13")
        );
        assert_eq!(window.stop_time, "13:13");
        let start = moment("2026-11-30", "12:13").unwrap();
        assert_eq!(
            window.schedule(),
            Ok(Schedule {
                start,
                stop_by: None,
                on_complete: None
            })
        );
        window.stop = true;
        window.on_complete = Some(OnComplete::Quit);
        assert_eq!(
            window.schedule(),
            Ok(Schedule {
                start,
                stop_by: Some(start + 3600),
                on_complete: Some(OnComplete::Quit)
            })
        );
        // A stop that is not after the start.
        window.stop_time = "12:13".to_owned();
        assert_eq!(window.schedule(), Err("schedule-stop-before-start"));
        window.stop_date = "2026-11-29".to_owned();
        window.stop_time = "23:00".to_owned();
        assert_eq!(window.schedule(), Err("schedule-stop-before-start"));
        // What is typed for a stop not asked for does not matter.
        window.stop = false;
        window.stop_time = "whenever".to_owned();
        assert!(window.schedule().is_ok());
        window.time = "soon".to_owned();
        assert_eq!(window.schedule(), Err("schedule-bad-moment"));
    }

    #[test]
    fn every_ending_has_a_name() {
        let i18n = I18n::new(crate::Language::English);
        for (ending, key) in ENDINGS {
            assert!(i18n.has(crate::Language::English, key), "{ending:?}: {key}");
        }
    }
}

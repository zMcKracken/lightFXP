// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Transfer Graph": the drawing of the speed readings.

use eframe::egui::{self, Color32, Pos2, Sense, Stroke};
use lightfxp_config::choices::{GraphGrid, GraphScale, GraphType};
use lightfxp_config::settings::Graph;

use crate::format;
use crate::graph::{READINGS, SpeedGraph};
use crate::i18n::I18n;
use crate::theme::parse_colour;

/// The colours of the graph: those of the preferences, or the theme's.
struct Colours {
    transfer: Color32,
    text: Color32,
    grid: Color32,
    border: Color32,
    plot: Color32,
    background: Option<Color32>,
}

impl Colours {
    fn of(settings: &Graph, ui: &egui::Ui) -> Self {
        let visuals = ui.visuals();
        Self {
            transfer: parse_colour(&settings.colour_transfer).unwrap_or(visuals.selection.bg_fill),
            text: parse_colour(&settings.colour_text).unwrap_or_else(|| visuals.weak_text_color()),
            grid: parse_colour(&settings.colour_grid)
                .unwrap_or(visuals.widgets.noninteractive.bg_stroke.color),
            border: parse_colour(&settings.colour_border)
                .unwrap_or(visuals.widgets.noninteractive.bg_stroke.color),
            plot: parse_colour(&settings.colour_graph_background)
                .unwrap_or(visuals.extreme_bg_color),
            background: parse_colour(&settings.colour_background),
        }
    }
}

/// Draws the graph into the space `ui` has left. `text_size` is FlashFXP's
/// "Fonts: Graph".
#[expect(
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a drawing: speeds and counts become positions on the screen, where a pixel is all the precision there is"
)]
pub fn show(
    ui: &mut egui::Ui,
    graph: &SpeedGraph,
    settings: &Graph,
    i18n: &I18n,
    display: format::Display,
    text_size: Option<f32>,
) {
    let colours = Colours::of(settings, ui);
    let font = egui::FontId::proportional(text_size.unwrap_or(10.0));
    let ceiling = graph.ceiling(settings.maximum_kbps);
    let (outer, response) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let painter = ui.painter_at(outer);
    if let Some(fill) = colours.background {
        painter.rect_filled(outer, 0.0, fill);
    }

    // FlashFXP "Scale Values": the figures to the left, to the right, on
    // both sides or nowhere. Room is made for them beside the plot.
    let top_label = display.speed(ceiling);
    let half_label = display.speed(ceiling / 2);
    let label_width = painter
        .layout_no_wrap(top_label.clone(), font.clone(), colours.text)
        .size()
        .x
        .max(
            painter
                .layout_no_wrap(half_label.clone(), font.clone(), colours.text)
                .size()
                .x,
        )
        + 8.0;
    let (left, right) = match settings.scale {
        GraphScale::None => (false, false),
        GraphScale::Left => (true, false),
        GraphScale::Right => (false, true),
        GraphScale::Both => (true, true),
    };
    let mut plot = outer.shrink(4.0);
    if left {
        plot.min.x += label_width;
    }
    if right {
        plot.max.x -= label_width;
    }
    if plot.width() < 20.0 || plot.height() < 12.0 {
        return;
    }
    painter.rect_filled(plot, 0.0, colours.plot);

    // FlashFXP "Grid Style": a line at each quarter of the height.
    for quarter in 1..4u8 {
        let y = plot.bottom() - plot.height() * f32::from(quarter) / 4.0;
        let stroke = Stroke::new(1.0, colours.grid);
        match settings.grid {
            GraphGrid::None => {}
            GraphGrid::Solid => {
                painter.hline(plot.x_range(), y, stroke);
            }
            GraphGrid::Dotted => {
                painter.extend(egui::Shape::dashed_line(
                    &[Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                    stroke,
                    2.0,
                    4.0,
                ));
            }
        }
    }

    // The readings, the newest at the right edge, one step a second.
    let step = plot.width() / READINGS.saturating_sub(1).max(1) as f32;
    let count = graph.readings().len();
    let height_of = |speed: u64| {
        let fraction = if ceiling == 0 {
            0.0
        } else {
            (speed as f64 / ceiling as f64).min(1.0) as f32
        };
        plot.bottom() - plot.height() * fraction
    };
    let points: Vec<Pos2> = graph
        .readings()
        .enumerate()
        .map(|(index, speed)| {
            let from_the_right = (count - 1 - index) as f32;
            Pos2::new(plot.right() - from_the_right * step, height_of(speed))
        })
        .collect();
    if !points.is_empty() {
        let outline = Stroke::new(1.5, colours.transfer);
        match settings.kind {
            GraphType::Line => {
                painter.add(egui::Shape::line(points.clone(), outline));
            }
            GraphType::Solid | GraphType::ThreeD => {
                // Filled down to the bottom: a strip for every pair of
                // readings, which is always a shape without dents.
                let fill = colours.transfer.gamma_multiply(0.55);
                for pair in points.windows(2) {
                    if let [from, to] = pair {
                        painter.add(egui::Shape::convex_polygon(
                            vec![
                                Pos2::new(from.x, plot.bottom()),
                                *from,
                                *to,
                                Pos2::new(to.x, plot.bottom()),
                            ],
                            fill,
                            Stroke::NONE,
                        ));
                    }
                }
                if settings.kind == GraphType::ThreeD {
                    // The same outline again, a little down and to the
                    // right, darker: the edge of a slab.
                    let shadow: Vec<Pos2> = points
                        .iter()
                        .map(|point| Pos2::new(point.x + 2.0, (point.y + 2.0).min(plot.bottom())))
                        .collect();
                    painter.add(egui::Shape::line(
                        shadow,
                        Stroke::new(2.0, colours.transfer.gamma_multiply(0.35)),
                    ));
                }
                painter.add(egui::Shape::line(points.clone(), outline));
            }
        }
    }
    painter.rect_stroke(
        plot,
        0.0,
        Stroke::new(1.0, colours.border),
        egui::StrokeKind::Inside,
    );

    let label = |x: f32, align: egui::Align2, y: f32, text: &str| {
        painter.text(Pos2::new(x, y), align, text, font.clone(), colours.text);
    };
    let middle = plot.center().y;
    if left {
        label(
            plot.left() - 4.0,
            egui::Align2::RIGHT_TOP,
            plot.top(),
            &top_label,
        );
        label(
            plot.left() - 4.0,
            egui::Align2::RIGHT_CENTER,
            middle,
            &half_label,
        );
    }
    if right {
        label(
            plot.right() + 4.0,
            egui::Align2::LEFT_TOP,
            plot.top(),
            &top_label,
        );
        label(
            plot.right() + 4.0,
            egui::Align2::LEFT_CENTER,
            middle,
            &half_label,
        );
    }

    // What a screen reader is told, and FlashFXP's hint window: the speed
    // now, and the one under the pointer unless "Disable hint window" is on.
    let now = graph.readings().next_back().unwrap_or(0);
    let said = i18n.t_with(
        "graph-now",
        &[
            ("speed", display.speed(now).into()),
            ("top", top_label.clone().into()),
        ],
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, said.clone()));
    if !settings.no_hint
        && let Some(pointer) = response.hover_pos().filter(|at| plot.contains(*at))
        && count > 0
    {
        let back = ((plot.right() - pointer.x) / step).round() as usize;
        if let Some(speed) = graph.readings().rev().nth(back) {
            response.on_hover_text_at_pointer(i18n.t_with(
                "graph-hint",
                &[
                    ("speed", display.speed(speed).into()),
                    ("seconds", back.into()),
                ],
            ));
        }
    }
}

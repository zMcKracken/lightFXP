// SPDX-License-Identifier: GPL-3.0-or-later

//! Icons drawn with vector shapes.
//!
//! The interface draws its own icons instead of using emoji or an icon font:
//! they look the same on every system, follow the theme colours, and do not
//! depend on which fonts happen to be installed.

use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    Vec2, WidgetInfo, pos2, vec2,
};

/// The available icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// A folder.
    Folder,
    /// A file.
    File,
    /// A symbolic link.
    Link,
    /// A closed padlock: encrypted.
    Lock,
    /// An open padlock: not encrypted.
    Unlock,
    /// A circular arrow.
    Refresh,
    /// An arrow pointing up and left: the parent folder.
    Up,
    /// An arrow pointing down.
    Download,
    /// An arrow pointing up.
    Upload,
    /// Two opposite arrows: site to site.
    SiteToSite,
    /// A check mark.
    Check,
    /// A cross.
    Cross,
    /// A lightning bolt: connect.
    Bolt,
    /// A triangle: start.
    Play,
    /// A square: stop.
    Stop,
    /// A plus sign.
    Plus,
    /// A magnifying glass.
    Search,
    /// A warning triangle.
    Warning,
    /// A server, as in the application icon.
    Server,
}

/// Draws an icon inline, sized to the current body text.
pub fn show(ui: &mut egui::Ui, icon: Icon, colour: Color32) -> Response {
    let size = ui.text_style_height(&egui::TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint(ui.painter(), rect, icon, colour);
    }
    response
}

/// A button with an icon before its label. `tint` colours the icon.
pub fn button(ui: &mut egui::Ui, icon: Icon, label: &str, tint: Color32) -> Response {
    const GAP: f32 = 6.0;
    let padding = ui.spacing().button_padding;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
    let text_size = galley.size();
    let icon_size = text_size.y;
    let width = padding.x * 2.0
        + icon_size
        + if label.is_empty() {
            0.0
        } else {
            GAP + text_size.x
        };
    let height = (text_size.y + padding.y * 2.0).max(ui.spacing().interact_size.y);

    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));

    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect.expand(visuals.expansion),
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(
            pos2(rect.left() + padding.x + icon_size / 2.0, rect.center().y),
            Vec2::splat(icon_size),
        );
        paint(ui.painter(), icon_rect, icon, tint);
        let text_pos = pos2(icon_rect.right() + GAP, rect.center().y - text_size.y / 2.0);
        ui.painter().galley(text_pos, galley, visuals.text_color());
    }
    response
}

/// Paints an icon into `rect`.
#[expect(clippy::too_many_lines, reason = "one match arm per icon")]
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, colour: Color32) {
    let rect = rect.shrink(rect.width() * 0.08);
    // Coordinates below are in a unit square with the origin at the top left.
    let at = |x: f32, y: f32| {
        pos2(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    let stroke = Stroke::new((rect.width() * 0.11).max(1.2), colour);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    let filled = |points: &[(f32, f32)]| {
        painter.add(Shape::convex_polygon(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            colour,
            Stroke::NONE,
        ));
    };
    let radius = |fraction: f32| corner(rect.width() * fraction);
    let unit = rect.width();

    match icon {
        Icon::Folder => {
            painter.rect_filled(
                Rect::from_min_max(at(0.0, 0.14), at(0.46, 0.5)),
                radius(0.1),
                colour,
            );
            painter.rect_filled(
                Rect::from_min_max(at(0.0, 0.28), at(1.0, 0.9)),
                radius(0.1),
                colour,
            );
        }
        Icon::File => {
            line(&[
                (0.62, 0.04),
                (0.18, 0.04),
                (0.18, 0.96),
                (0.84, 0.96),
                (0.84, 0.28),
                (0.62, 0.04),
            ]);
            line(&[(0.62, 0.04), (0.62, 0.28), (0.84, 0.28)]);
        }
        Icon::Link => {
            line(&[(0.2, 0.8), (0.8, 0.2)]);
            line(&[(0.4, 0.2), (0.8, 0.2), (0.8, 0.6)]);
        }
        Icon::Lock | Icon::Unlock => {
            painter.rect_filled(
                Rect::from_min_max(at(0.14, 0.46), at(0.86, 0.98)),
                radius(0.12),
                colour,
            );
            // The shackle: closed over the body, or swung open to the side.
            let (centre_x, end_y) = if icon == Icon::Lock {
                (0.5, 0.46)
            } else {
                (0.26, 0.3)
            };
            let mut shackle = vec![at(centre_x - 0.22, 0.46)];
            shackle.extend(arc(at(centre_x, 0.28), unit * 0.22, 180.0, 360.0));
            shackle.push(at(centre_x + 0.22, end_y));
            painter.add(Shape::line(shackle, stroke));
        }
        Icon::Refresh => {
            painter.add(Shape::line(
                arc(at(0.5, 0.5), unit * 0.38, 40.0, 320.0),
                stroke,
            ));
            filled(&[(0.98, 0.06), (0.98, 0.46), (0.6, 0.38)]);
        }
        Icon::Up => {
            line(&[(0.24, 0.94), (0.24, 0.3), (0.94, 0.3)]);
            line(&[(0.02, 0.5), (0.24, 0.26), (0.46, 0.5)]);
        }
        Icon::Download => {
            line(&[(0.5, 0.04), (0.5, 0.8)]);
            line(&[(0.18, 0.5), (0.5, 0.82), (0.82, 0.5)]);
            line(&[(0.1, 0.98), (0.9, 0.98)]);
        }
        Icon::Upload => {
            line(&[(0.5, 0.96), (0.5, 0.2)]);
            line(&[(0.18, 0.5), (0.5, 0.18), (0.82, 0.5)]);
            line(&[(0.1, 0.02), (0.9, 0.02)]);
        }
        Icon::SiteToSite => {
            line(&[(0.04, 0.32), (0.96, 0.32)]);
            line(&[(0.72, 0.1), (0.96, 0.32), (0.72, 0.54)]);
            line(&[(0.96, 0.7), (0.04, 0.7)]);
            line(&[(0.28, 0.48), (0.04, 0.7), (0.28, 0.92)]);
        }
        Icon::Check => line(&[(0.08, 0.54), (0.38, 0.84), (0.94, 0.18)]),
        Icon::Cross => {
            line(&[(0.14, 0.14), (0.86, 0.86)]);
            line(&[(0.86, 0.14), (0.14, 0.86)]);
        }
        Icon::Bolt => {
            // Two convex halves of a lightning bolt.
            filled(&[(0.62, 0.0), (0.16, 0.56), (0.5, 0.56)]);
            filled(&[(0.5, 0.44), (0.84, 0.44), (0.38, 1.0)]);
            filled(&[(0.62, 0.0), (0.5, 0.56), (0.5, 0.44)]);
        }
        Icon::Play => filled(&[(0.2, 0.08), (0.92, 0.5), (0.2, 0.92)]),
        Icon::Stop => {
            painter.rect_filled(
                Rect::from_min_max(at(0.14, 0.14), at(0.86, 0.86)),
                radius(0.1),
                colour,
            );
        }
        Icon::Plus => {
            line(&[(0.5, 0.1), (0.5, 0.9)]);
            line(&[(0.1, 0.5), (0.9, 0.5)]);
        }
        Icon::Search => {
            painter.circle_stroke(at(0.42, 0.42), unit * 0.3, stroke);
            line(&[(0.64, 0.64), (0.96, 0.96)]);
        }
        Icon::Warning => {
            painter.add(Shape::closed_line(
                vec![at(0.5, 0.06), at(0.98, 0.92), at(0.02, 0.92)],
                stroke,
            ));
            line(&[(0.5, 0.36), (0.5, 0.64)]);
            painter.circle_filled(at(0.5, 0.78), stroke.width * 0.6, colour);
        }
        Icon::Server => {
            painter.rect_stroke(
                Rect::from_min_max(at(0.06, 0.1), at(0.94, 0.9)),
                radius(0.18),
                stroke,
                StrokeKind::Inside,
            );
            line(&[(0.26, 0.38), (0.74, 0.38)]);
            line(&[(0.26, 0.64), (0.5, 0.64)]);
            painter.circle_filled(at(0.72, 0.64), stroke.width * 0.6, colour);
        }
    }
}

/// Points along a circular arc, with angles in degrees measured clockwise from the positive x axis.
fn arc(centre: Pos2, radius: f32, from_degrees: f32, to_degrees: f32) -> Vec<Pos2> {
    const STEPS: u8 = 16;
    (0..=STEPS)
        .map(|step| {
            let t = f32::from(step) / f32::from(STEPS);
            let angle = (from_degrees + (to_degrees - from_degrees) * t).to_radians();
            pos2(
                centre.x + radius * angle.cos(),
                centre.y + radius * angle.sin(),
            )
        })
        .collect()
}

/// A corner radius from a length in points.
fn corner(points: f32) -> CornerRadius {
    // Icons are a few dozen points across, so the radius always fits.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small positive value"
    )]
    CornerRadius::same(points.round().clamp(0.0, 255.0) as u8)
}

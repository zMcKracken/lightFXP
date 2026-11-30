// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Folder Tree": the drawing of a pane's folders as a tree.

use eframe::egui::{self, Pos2, RichText, Sense, Vec2};

use crate::i18n::I18n;
use crate::theme::Palette;
use crate::tree::{FolderTree, Paths};
use crate::ui::icons::{self, Icon};

const ROW_HEIGHT: f32 = 22.0;
/// How far each level is set in from the one above.
const INDENT: f32 = 14.0;

/// What the tree is drawn with.
#[derive(Clone, Copy)]
pub struct TreeLook<'a> {
    /// Texts.
    pub i18n: &'a I18n,
    /// Colours.
    pub palette: &'a Palette,
    /// FlashFXP "Folder Tree: Double click to change folder": a click
    /// alone only picks a folder.
    pub double_click: bool,
    /// FlashFXP "Fonts: File List".
    pub text_size: Option<f32>,
}

/// Draws the tree of a pane into the space `ui` has left. Returns the
/// folder to go to, when one was chosen.
pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    tree: &mut FolderTree,
    paths: Paths,
    look: TreeLook<'_>,
) -> Option<String> {
    let nodes = tree.nodes(paths);
    let row_height = crate::theme::list_text_size(ui, look.text_size, ROW_HEIGHT);
    let mut go_to = None;
    let mut toggled = None;
    let mut picked = None;
    egui::ScrollArea::both()
        .id_salt((id, "tree"))
        .auto_shrink(false)
        .show_rows(ui, row_height, nodes.len(), |ui, shown| {
            for node in nodes.get(shown).unwrap_or_default() {
                ui.horizontal(|ui| {
                    ui.set_height(row_height);
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let depth = u16::try_from(node.depth).unwrap_or(u16::MAX);
                    ui.add_space(f32::from(depth) * INDENT);
                    if node.branches {
                        let key = if node.open {
                            "tree-collapse"
                        } else {
                            "tree-expand"
                        };
                        let said = look.i18n.t_with(key, &[("name", node.name.clone().into())]);
                        if twisty(ui, node.open, &said).clicked() {
                            toggled = Some(node.path.clone());
                        }
                    } else {
                        ui.add_space(twisty_size(ui));
                    }
                    icons::show(ui, Icon::Folder, look.palette.folder);
                    // What a click chose, or else where the pane is.
                    let marked = tree
                        .picked
                        .as_deref()
                        .map_or(node.current, |chosen| chosen == node.path);
                    let name = RichText::new(&node.name);
                    let name = match look.palette.chosen.list_text {
                        Some(colour) => name.color(colour),
                        None => name,
                    };
                    let folder = ui.selectable_label(marked, name);
                    if folder.double_clicked() || (folder.clicked() && !look.double_click) {
                        go_to = Some(node.path.clone());
                    } else if folder.clicked() {
                        picked = Some(node.path.clone());
                    }
                });
            }
        });
    if let Some(path) = toggled {
        tree.toggle(&path);
    }
    if picked.is_some() {
        tree.picked = picked;
    }
    go_to
}

fn twisty_size(ui: &egui::Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Body)
}

/// The small triangle that shows the branches of a folder or puts them
/// away: pointing right when they are away, down when they are shown.
fn twisty(ui: &mut egui::Ui, open: bool, said: &str) -> egui::Response {
    let size = twisty_size(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), said));
    if ui.is_rect_visible(rect) {
        let colour = ui.style().interact(&response).fg_stroke.color;
        let (centre, reach) = (rect.center(), size * 0.22);
        let points = if open {
            vec![
                Pos2::new(centre.x - reach, centre.y - reach * 0.6),
                Pos2::new(centre.x + reach, centre.y - reach * 0.6),
                Pos2::new(centre.x, centre.y + reach * 0.8),
            ]
        } else {
            vec![
                Pos2::new(centre.x - reach * 0.6, centre.y - reach),
                Pos2::new(centre.x + reach * 0.8, centre.y),
                Pos2::new(centre.x - reach * 0.6, centre.y + reach),
            ]
        };
        ui.painter().add(egui::Shape::convex_polygon(
            points,
            colour,
            egui::Stroke::NONE,
        ));
    }
    response
}

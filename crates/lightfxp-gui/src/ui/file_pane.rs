// SPDX-License-Identifier: GPL-3.0-or-later

//! One file pane: connection header, path, and the file table.

use eframe::egui::{self, Align, Layout, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use lightfxp_config::choices::{ListStyle, SortColumn};

use crate::format;
use crate::i18n::I18n;
use crate::model::{FileKind, Pane, Security};
use crate::theme::Palette;
use crate::ui::icons::{self, Icon};

const ROW_HEIGHT: f32 = 22.0;
const HEADER_HEIGHT: f32 = 24.0;

/// What the user did in a pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneAction {
    /// Clicked in the pane: it becomes the active one.
    Activate,
    /// Double-clicked the row with this index.
    Open(usize),
    /// Asked for the parent folder.
    GoUp,
    /// Typed a path and pressed Enter.
    GoTo(String),
    /// Asked for a fresh listing.
    Refresh,
    /// Asked to transfer what is selected to the other pane.
    Transfer,
    /// Asked to queue what is selected.
    Queue,
    /// Asked to delete what is selected.
    Delete,
    /// Asked to rename the selected entry.
    Rename,
    /// Asked for a new folder here.
    NewFolder,
    /// Asked to look at the selected file.
    View,
    /// Asked to change the selected file.
    Edit,
    /// Asked for the addresses of what is selected to be copied.
    CopyUrl,
    /// Asked for hidden files to be shown, or not shown any more.
    ToggleHidden,
    /// Asked for this pane to show the files of this computer.
    ShowLocal,
    /// Asked for this pane to connect to the stored site with this identifier.
    Connect(String),
    /// Asked for the connection of this pane to be closed.
    Disconnect,
    /// Asked for the Site Manager, to connect this pane from there.
    SiteManager,
    /// What is selected in the other pane was dragged here and let go.
    DroppedFromOther,
    /// The heading of a column was clicked: the list is to be ordered by it.
    Sort(lightfxp_config::choices::SortColumn),
}

/// What is being dragged out of a pane: its rows that are selected.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Dragged {
    /// The pane they are dragged out of.
    from: String,
}

/// A stored site, as the menu that connects a pane lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteChoice {
    /// What identifies the site.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The group it is in, written out; empty for none.
    pub group: String,
}

/// What marks some names in a file list: FlashFXP's "Highlights" and the
/// colour of what the skip list would leave out.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    /// Masks and the colour of the names that match, first match first.
    pub highlights: Vec<(String, egui::Color32)>,
    /// The skip list in force, when its matches are to be shown.
    pub skiplist: Vec<lightfxp_config::rules::SkipEntry>,
}

impl Marks {
    /// The colour a name is written in, if anything marks it. A name the
    /// skip list leaves out is shown as such before any highlight.
    #[must_use]
    pub fn colour_of(
        &self,
        name: &str,
        path: &str,
        is_folder: bool,
        palette: &Palette,
    ) -> Option<egui::Color32> {
        use lightfxp_config::rules::{SkipCandidate, mask_matches};
        if let Some(colour) = palette.chosen.skipped {
            let full = format!("{}/{name}", path.trim_end_matches('/'));
            let candidate = SkipCandidate {
                name,
                path: &full,
                is_folder,
            };
            if self.skiplist.iter().any(|entry| entry.matches(candidate)) {
                return Some(colour);
            }
        }
        self.highlights
            .iter()
            .find(|(mask, _)| mask_matches(mask, name))
            .map(|(_, colour)| *colour)
    }
}

/// How the panes are drawn: language, colours, formats, marks.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The translations.
    pub i18n: &'a I18n,
    /// The colours.
    pub palette: &'a Palette,
    /// How sizes are written.
    pub display: format::Display,
    /// What marks some names.
    pub marks: &'a Marks,
    /// The stored sites a pane can be connected to.
    pub sites: &'a [SiteChoice],
    /// FlashFXP "View > Left / Right Folder Tree" and "Layout: Folder
    /// Tree": whether this pane shows its tree, and beside the list
    /// (horizontal) or above it (vertical).
    pub tree: Option<lightfxp_config::choices::Orientation>,
    /// FlashFXP "Folder Tree: Double click to change folder".
    pub tree_double_click: bool,
    /// FlashFXP "Grid lines": a line under every row of the lists.
    pub grid_lines: bool,
    /// FlashFXP "Full row select": the whole row of what is selected is
    /// marked, not its name alone.
    pub full_row_select: bool,
    /// FlashFXP "Fonts: File Listing": the size of the text of the lists.
    pub list_text_size: Option<f32>,
    /// FlashFXP "Auto size file list columns": columns as wide as what
    /// is in them, or as wide as they were left.
    pub autosize_columns: bool,
    /// FlashFXP `CDiT`: the sizes folders are listed with count in the
    /// total of what is selected.
    pub folders_in_selection_size: bool,
    /// FlashFXP "Display: List Icons": every column, or the names alone,
    /// in rows of the usual height or taller ones.
    pub list_style: lightfxp_config::choices::ListStyle,
    /// FlashFXP "Display: Break Menu at (lines)": how many entries a menu
    /// of sites shows before the rest go under "More". Zero never breaks.
    pub break_menu_at: usize,
}

/// Draws a pane and returns what the user did in it. `id` distinguishes the
/// two panes' widget state; `active` marks the pane commands apply to.
pub fn show(
    ui: &mut egui::Ui,
    id: &str,
    pane: &mut Pane,
    active: bool,
    look: &Look<'_>,
) -> Vec<PaneAction> {
    let Look {
        i18n,
        palette,
        display,
        sites,
        folders_in_selection_size,
        ..
    } = *look;
    let mut actions = Vec::new();
    header(
        ui,
        pane,
        active,
        (i18n, palette, sites, look.break_menu_at),
        &mut actions,
    );

    let path = ui.add(
        egui::TextEdit::singleline(&mut pane.path)
            .hint_text(i18n.t("pane-path-hint"))
            .desired_width(f32::INFINITY)
            .font(egui::TextStyle::Monospace),
    );
    if path.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        actions.push(PaneAction::GoTo(pane.path.clone()));
    }
    if path.gained_focus() {
        actions.push(PaneAction::Activate);
    }
    ui.add_space(2.0);

    // Reserve the last line for the summary before the table takes the rest.
    let summary_height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    let table_height = (ui.available_height() - summary_height).max(ROW_HEIGHT * 2.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), table_height),
        Layout::top_down(Align::Min),
        |ui| {
            if let Some(orientation) = look.tree.filter(|_| pane.security != Security::Offline) {
                folder_tree(ui, id, pane, look, orientation, &mut actions);
            }
            // "File Listing: Background", and its offline variant.
            let background = if pane.security == Security::Offline {
                palette.chosen.list_background_offline
            } else {
                palette.chosen.list_background
            };
            match background {
                Some(fill) => {
                    egui::Frame::new().fill(fill).show(ui, |ui| {
                        table(ui, id, pane, look, &mut actions);
                    });
                }
                None => table(ui, id, pane, look, &mut actions),
            }
        },
    );

    let (folders, files, bytes) = pane.totals();
    ui.horizontal(|ui| {
        ui.weak(i18n.t_with(
            "pane-summary",
            &[
                ("folders", folders.into()),
                ("files", files.into()),
                ("size", display.size(bytes).into()),
            ],
        ));
        // What is selected, and how much it weighs.
        if !pane.selected.is_empty() {
            let (count, bytes) = pane.selection_total(folders_in_selection_size);
            ui.label(i18n.t_with(
                "pane-selected",
                &[
                    ("count", count.into()),
                    ("size", display.size(bytes).into()),
                ],
            ));
        }
    });
    actions
}

/// FlashFXP "Folder Tree": the folders of the pane as a tree, in a part
/// of the list's space that can be made wider or narrower.
fn folder_tree(
    ui: &mut egui::Ui,
    id: &str,
    pane: &mut Pane,
    look: &Look<'_>,
    orientation: lightfxp_config::choices::Orientation,
    actions: &mut Vec<PaneAction>,
) {
    use lightfxp_config::choices::Orientation;
    let panel = match orientation {
        Orientation::Horizontal => egui::Panel::left(egui::Id::unique((id, "tree_beside")))
            .default_size(170.0)
            .min_size(70.0),
        Orientation::Vertical => egui::Panel::top(egui::Id::unique((id, "tree_above")))
            .default_size((ui.available_height() / 3.0).max(ROW_HEIGHT * 2.0))
            .min_size(ROW_HEIGHT * 2.0),
    };
    let paths = pane.paths();
    let tree_look = crate::ui::tree::TreeLook {
        i18n: look.i18n,
        palette: look.palette,
        double_click: look.tree_double_click,
        text_size: look.list_text_size,
    };
    panel
        .resizable(true)
        .frame(egui::Frame::new().inner_margin(egui::Margin::same(2)))
        .show(ui, |ui| {
            if let Some(path) = crate::ui::tree::show(ui, id, &mut pane.tree, paths, tree_look) {
                actions.push(PaneAction::Activate);
                actions.push(PaneAction::GoTo(path));
            }
        });
}

/// The mark beside the heading of the column a list is ordered by: a
/// small triangle, pointing up from first to last and down the other way.
fn sort_arrow(ui: &mut egui::Ui, descending: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(9.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (centre, reach) = (rect.center(), 3.5);
    let tip = if descending { reach } else { -reach };
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(centre.x - reach, centre.y - tip),
            egui::pos2(centre.x + reach, centre.y - tip),
            egui::pos2(centre.x, centre.y + tip),
        ],
        ui.visuals().weak_text_color(),
        egui::Stroke::NONE,
    ));
}

fn header(
    ui: &mut egui::Ui,
    pane: &Pane,
    active: bool,
    (i18n, palette, sites, break_menu_at): (&I18n, &Palette, &[SiteChoice], usize),
    actions: &mut Vec<PaneAction>,
) {
    ui.horizontal(|ui| {
        let (title, badge, colour) = match &pane.security {
            Security::Local => (i18n.t("pane-local"), None, ui.visuals().text_color()),
            Security::Offline => (
                i18n.t("pane-not-connected"),
                None,
                ui.visuals().weak_text_color(),
            ),
            Security::Plain => (
                pane.title.clone(),
                Some((Icon::Unlock, i18n.t("pane-insecure"))),
                palette.insecure,
            ),
            Security::Encrypted(protocol) => (
                pane.title.clone(),
                Some((
                    Icon::Lock,
                    i18n.t_with("pane-secure", &[("protocol", protocol.clone().into())]),
                )),
                palette.secure,
            ),
        };
        if let Some((icon, hint)) = badge {
            icons::show(ui, icon, colour).on_hover_text(hint);
        }
        // The active pane, the one toolbar commands apply to, carries the accent colour.
        let title = RichText::new(title).strong().size(15.0);
        // "Information Bar: Active" and "Normal".
        ui.label(if active {
            title.color(palette.chosen.bar_active.unwrap_or(palette.accent))
        } else {
            match palette.chosen.bar_normal {
                Some(colour) => title.color(colour),
                None => title,
            }
        });
        if let Security::Encrypted(protocol) = &pane.security {
            ui.label(RichText::new(protocol).small().color(colour));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tint = ui.visuals().text_color();
            if icons::button(ui, Icon::Refresh, "", tint)
                .on_hover_text(i18n.t("action-refresh"))
                .clicked()
            {
                actions.push(PaneAction::Refresh);
            }
            if icons::button(ui, Icon::Up, "", tint)
                .on_hover_text(i18n.t("action-up"))
                .clicked()
            {
                actions.push(PaneAction::GoUp);
            }
            if icons::button(ui, Icon::Plus, "", tint)
                .on_hover_text(i18n.t("action-new-folder"))
                .clicked()
            {
                actions.push(PaneAction::Activate);
                actions.push(PaneAction::NewFolder);
            }
            // What this pane shows: this computer, or a site. Either pane
            // can be connected, and two connected panes are what a
            // site-to-site transfer needs.
            let connect = icons::button(ui, Icon::Bolt, &i18n.t("pane-connect"), palette.accent)
                .on_hover_text(i18n.t("pane-connect-hint"));
            egui::Popup::menu(&connect).show(|ui| {
                if let Some(action) = connect_menu(ui, pane, i18n, (sites, break_menu_at)) {
                    actions.push(PaneAction::Activate);
                    actions.push(action);
                }
            });
        });
    });
}

/// FlashFXP "Break Menu at (lines)": where a list of that many entries is
/// cut so that no part of the menu is longer than `at`. Zero never cuts.
#[must_use]
pub fn menu_break(entries: usize, at: usize) -> Option<usize> {
    (at > 0 && entries > at).then_some(at)
}

/// The entries of a menu of sites, the ones past the break under "More",
/// and those past the next break under the "More" of that. Returns the
/// identifier of the site chosen.
fn site_entries(
    ui: &mut egui::Ui,
    sites: &[&SiteChoice],
    break_at: usize,
    more: &str,
) -> Option<String> {
    let mut chosen = None;
    let (shown, rest) = match menu_break(sites.len(), break_at) {
        Some(at) => sites.split_at(at),
        None => (sites, &[][..]),
    };
    for site in shown {
        if ui.button(&site.name).clicked() {
            chosen = Some(site.id.clone());
        }
    }
    if !rest.is_empty() {
        ui.menu_button(more, |ui| {
            if let Some(id) = site_entries(ui, rest, break_at, more) {
                chosen = Some(id);
            }
        });
    }
    chosen
}

/// The menu that says what a pane shows. Returns what was chosen.
fn connect_menu(
    ui: &mut egui::Ui,
    pane: &Pane,
    i18n: &I18n,
    (sites, break_menu_at): (&[SiteChoice], usize),
) -> Option<PaneAction> {
    let mut chosen = None;
    let local = pane.security == Security::Local;
    if ui
        .add_enabled(!local, egui::Button::new(i18n.t("pane-show-local")))
        .clicked()
    {
        chosen = Some(PaneAction::ShowLocal);
    }
    let connected = matches!(pane.security, Security::Plain | Security::Encrypted(_));
    if ui
        .add_enabled(connected, egui::Button::new(i18n.t("action-disconnect")))
        .clicked()
    {
        chosen = Some(PaneAction::Disconnect);
    }
    ui.separator();
    if sites.is_empty() {
        ui.weak(i18n.t("pane-no-sites"));
    }
    // Sites outside any group first, then one submenu for each group.
    let more = i18n.t("menu-more");
    let loose: Vec<&SiteChoice> = sites.iter().filter(|site| site.group.is_empty()).collect();
    if let Some(id) = site_entries(ui, &loose, break_menu_at, &more) {
        chosen = Some(PaneAction::Connect(id));
    }
    let mut groups: Vec<&str> = sites
        .iter()
        .map(|site| site.group.as_str())
        .filter(|group| !group.is_empty())
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    groups.retain(|group| seen.insert(*group));
    for group in groups {
        ui.menu_button(group, |ui| {
            let inside: Vec<&SiteChoice> =
                sites.iter().filter(|site| site.group == group).collect();
            if let Some(id) = site_entries(ui, &inside, break_menu_at, &more) {
                chosen = Some(PaneAction::Connect(id));
            }
        });
    }
    ui.separator();
    if ui.button(i18n.t("menu-sites-manager")).clicked() {
        chosen = Some(PaneAction::SiteManager);
    }
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// FlashFXP "Grid lines": a line under the cell being drawn.
fn grid_line(ui: &egui::Ui, wanted: bool) {
    if wanted {
        let cell = ui.max_rect();
        // Just inside the cell: a column that clips would cut off a line
        // drawn on its very edge.
        ui.painter().hline(
            cell.x_range(),
            cell.bottom() - 0.5,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
}

/// The menu of a right click on a row. Returns what was chosen.
fn row_menu(
    ui: &mut egui::Ui,
    i18n: &I18n,
    (hidden_shown, on_a_site): (bool, bool),
) -> Option<PaneAction> {
    let mut chosen = None;
    for (key, action) in [
        ("action-transfer", PaneAction::Transfer),
        ("action-queue", PaneAction::Queue),
        ("action-view", PaneAction::View),
        ("action-edit", PaneAction::Edit),
        ("action-delete", PaneAction::Delete),
        ("action-rename", PaneAction::Rename),
    ] {
        if matches!(action, PaneAction::Delete | PaneAction::View) {
            ui.separator();
        }
        if ui.button(i18n.t(key)).clicked() {
            chosen = Some(action);
            ui.close();
        }
    }
    // FlashFXP "Copy URL": a file on this computer has no address to give.
    if on_a_site && ui.button(i18n.t("action-copy-url")).clicked() {
        chosen = Some(PaneAction::CopyUrl);
        ui.close();
    }
    chosen.or_else(|| folder_menu(ui, i18n, hidden_shown))
}

/// The part of the menu that is about the folder shown and not about a
/// row: all there is in the menu of the `..` row and of the empty space
/// below the rows. Returns what was chosen.
fn folder_menu(ui: &mut egui::Ui, i18n: &I18n, hidden_shown: bool) -> Option<PaneAction> {
    let mut chosen = None;
    if ui.button(i18n.t("action-new-folder")).clicked() {
        chosen = Some(PaneAction::NewFolder);
    }
    ui.separator();
    if ui.button(i18n.t("action-refresh")).clicked() {
        chosen = Some(PaneAction::Refresh);
    }
    let mut shown = hidden_shown;
    if ui
        .checkbox(&mut shown, i18n.t("action-show-hidden"))
        .changed()
    {
        chosen = Some(PaneAction::ToggleHidden);
    }
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

#[expect(clippy::too_many_lines, reason = "the table and what its rows report")]
fn table(
    ui: &mut egui::Ui,
    id: &str,
    pane: &mut Pane,
    look: &Look<'_>,
    actions: &mut Vec<PaneAction>,
) {
    let Look {
        i18n,
        palette,
        display,
        marks,
        grid_lines,
        full_row_select,
        list_text_size: text_size,
        autosize_columns: autosize,
        list_style,
        ..
    } = *look;
    // FlashFXP "Display: List Icons": all that is known of each entry, or
    // its name alone; with large icons, in taller rows.
    let details = list_style == ListStyle::Details;
    let roomy = list_style == ListStyle::LargeIcons;
    let mut clicked = None;
    let mut opened = None;
    let mut context = None;
    let mut chosen = None;
    let mut go_up = false;
    let mut on_parent = false;
    let mut dragged = None;
    let mut sort = None;
    let (sorted_by, descending) = pane.sort.shown();
    let rows = &pane.rows;
    let selected = &pane.selected;
    let path_of_pane = pane.path.as_str();
    let hidden_shown = pane.show_hidden;
    let on_a_site = matches!(pane.security, Security::Plain | Security::Encrypted(_));
    // The first row is `..` wherever there is a folder above this one.
    let parent_rows = usize::from(pane.has_parent());

    // The space the rows leave empty has a menu too: with nothing in the
    // folder there would be no other way to the folder's commands.
    let around = ui.scope_builder(egui::UiBuilder::new().sense(Sense::click()), |ui| {
        let row_height = crate::theme::list_text_size(ui, text_size, ROW_HEIGHT)
            + if roomy { 12.0 } else { 0.0 };
        let column = |width: f32| {
            if autosize {
                Column::auto().at_least(width)
            } else {
                Column::initial(width).at_least(40.0)
            }
        };
        TableBuilder::new(ui)
            .id_salt(id)
            .striped(true)
            .resizable(true)
            .sense(Sense::click_and_drag())
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(Column::remainder().at_least(160.0).clip(true))
            .columns(column(64.0), usize::from(details))
            .columns(column(118.0), usize::from(details))
            .columns(column(84.0), usize::from(details))
            .columns(column(70.0), usize::from(details))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .header(HEADER_HEIGHT, |mut header| {
                let columns = [
                    ("column-name", SortColumn::Name),
                    ("column-size", SortColumn::Size),
                    ("column-modified", SortColumn::Date),
                    ("column-permissions", SortColumn::Attributes),
                    ("column-owner", SortColumn::Owner),
                ];
                let shown = if details { columns.len() } else { 1 };
                for (key, column) in columns.into_iter().take(shown) {
                    header.col(|ui| {
                        // A click orders the list by this column; another
                        // turns it round.
                        let heading =
                            egui::Button::new(RichText::new(i18n.t(key)).strong()).frame(false);
                        if ui.add(heading).clicked() {
                            sort = Some(column);
                        }
                        if column == sorted_by {
                            sort_arrow(ui, descending);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(row_height, rows.len() + parent_rows, |mut row| {
                    if row.index() < parent_rows {
                        row.col(|ui| {
                            grid_line(ui, grid_lines);
                            icons::show(ui, Icon::Up, palette.folder);
                            ui.add(
                                egui::Label::new(RichText::new("..").strong()).selectable(false),
                            );
                        });
                        for _ in 0..(if details { 4 } else { 0 }) {
                            row.col(|ui| grid_line(ui, grid_lines));
                        }
                        let response = row.response().on_hover_text(i18n.t("action-up"));
                        if response.double_clicked() {
                            go_up = true;
                        } else if response.clicked() || response.secondary_clicked() {
                            on_parent = true;
                        }
                        response.context_menu(|ui| {
                            if let Some(action) = folder_menu(ui, i18n, hidden_shown) {
                                chosen = Some(action);
                            }
                        });
                        return;
                    }
                    let index = row.index() - parent_rows;
                    let Some(file) = rows.get(index) else {
                        return;
                    };
                    // FlashFXP "Full row select": the whole row, or the name alone.
                    let is_selected = selected.contains(&index);
                    row.set_selected(full_row_select && is_selected);

                    row.col(|ui| {
                        grid_line(ui, grid_lines);
                        // The name alone is marked when the row is not.
                        if is_selected && !full_row_select {
                            ui.painter().rect_filled(
                                ui.max_rect(),
                                0.0,
                                ui.visuals().selection.bg_fill,
                            );
                        }
                        let (icon, colour) = match file.kind {
                            FileKind::Folder => (Icon::Folder, palette.folder),
                            FileKind::File => (Icon::File, ui.visuals().weak_text_color()),
                            FileKind::Link => (Icon::Link, palette.accent),
                        };
                        icons::show(ui, icon, colour);
                        let name = RichText::new(&file.name);
                        let name = if file.kind == FileKind::Folder {
                            name.strong()
                        } else {
                            name
                        };
                        // A highlight or the skip list first, then the colour
                        // chosen for all names, then the theme's.
                        let is_folder = file.kind == FileKind::Folder;
                        let marked = marks
                            .colour_of(&file.name, path_of_pane, is_folder, palette)
                            .or(palette.chosen.list_text);
                        let name = match marked {
                            Some(colour) => name.color(colour),
                            None => name,
                        };
                        ui.add(egui::Label::new(name).truncate().selectable(false));
                    });
                    if details {
                        row.col(|ui| {
                            grid_line(ui, grid_lines);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if let Some(size) = file.size {
                                    ui.add(egui::Label::new(display.size(size)).selectable(false));
                                }
                            });
                        });
                        row.col(|ui| {
                            grid_line(ui, grid_lines);
                            ui.add(egui::Label::new(&file.modified).selectable(false));
                        });
                        row.col(|ui| {
                            grid_line(ui, grid_lines);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&file.permissions).monospace().weak(),
                                )
                                .selectable(false),
                            );
                        });
                        row.col(|ui| {
                            grid_line(ui, grid_lines);
                            ui.add(
                                egui::Label::new(RichText::new(&file.owner).weak())
                                    .truncate()
                                    .selectable(false),
                            );
                        });
                    }

                    let response = row.response();
                    if response.double_clicked() {
                        opened = Some(index);
                    } else if response.clicked() {
                        clicked = Some(index);
                    } else if response.secondary_clicked() {
                        context = Some(index);
                    }
                    // FlashFXP "Drag Drop": a row can be dragged to the
                    // other pane, and takes the rest of the selection along.
                    if response.drag_started() {
                        dragged = Some(index);
                    }
                    response.dnd_set_drag_payload(Dragged {
                        from: id.to_owned(),
                    });
                    response.context_menu(|ui| {
                        if let Some(action) = row_menu(ui, i18n, (hidden_shown, on_a_site)) {
                            chosen = Some(action);
                        }
                    });
                });
            });
    });
    let mut in_the_empty_space = false;
    if around.response.clicked() || around.response.secondary_clicked() {
        in_the_empty_space = true;
    }
    // Something dragged out of the other pane: marked while it is held
    // over this one, and taken when it is let go here.
    let from_other = |held: &std::sync::Arc<Dragged>| held.from != id;
    if around
        .response
        .dnd_hover_payload::<Dragged>()
        .is_some_and(|held| from_other(&held))
    {
        ui.painter().rect_stroke(
            around.response.rect,
            2.0,
            egui::Stroke::new(2.0, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    if around
        .response
        .dnd_release_payload::<Dragged>()
        .is_some_and(|held| from_other(&held))
    {
        actions.push(PaneAction::Activate);
        actions.push(PaneAction::DroppedFromOther);
    }
    // A row that is dragged without being selected is what is dragged.
    if let Some(index) = dragged {
        actions.push(PaneAction::Activate);
        if !pane.selected.contains(&index) {
            pane.selected.clear();
            pane.selected.insert(index);
        }
    }
    around.response.context_menu(|ui| {
        if let Some(action) = folder_menu(ui, i18n, hidden_shown) {
            chosen = Some(action);
        }
    });

    if go_up {
        actions.push(PaneAction::Activate);
        actions.push(PaneAction::GoUp);
    }
    if let Some(column) = sort {
        actions.push(PaneAction::Activate);
        actions.push(PaneAction::Sort(column));
    }
    // A click on `..` or beside the rows is a click on none of them.
    if on_parent || in_the_empty_space {
        actions.push(PaneAction::Activate);
        pane.selected.clear();
    }
    if let Some(index) = opened {
        actions.push(PaneAction::Activate);
        actions.push(PaneAction::Open(index));
    }
    // A right click on something not selected selects it alone, as file
    // managers do: the menu then speaks of what is under the pointer.
    if let Some(index) = context {
        actions.push(PaneAction::Activate);
        if !pane.selected.contains(&index) {
            pane.selected.clear();
            pane.selected.insert(index);
        }
    }
    if let Some(action) = chosen {
        actions.push(PaneAction::Activate);
        actions.push(action);
    }
    if let Some(index) = clicked {
        actions.push(PaneAction::Activate);
        let additive = ui.input(|input| input.modifiers.command || input.modifiers.shift);
        if !additive {
            pane.selected.clear();
        }
        if !pane.selected.remove(&index) {
            pane.selected.insert(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::Color32;
    use lightfxp_config::rules::{SkipCompare, SkipEntry};

    use super::*;
    use crate::theme::Theme;

    #[test]
    fn a_long_menu_is_cut_where_the_preferences_say() {
        assert_eq!(menu_break(30, 25), Some(25));
        assert_eq!(menu_break(26, 25), Some(25));
        assert_eq!(menu_break(25, 25), None, "it fits as it is");
        assert_eq!(menu_break(3, 25), None);
        assert_eq!(menu_break(1000, 0), None, "zero never breaks");
        assert_eq!(menu_break(2, 1), Some(1));
        assert_eq!(menu_break(0, 1), None);
    }

    #[test]
    fn a_name_is_marked_by_the_skip_list_first_then_by_the_first_highlight() {
        let (red, green, blue) = (
            Color32::from_rgb(255, 0, 0),
            Color32::from_rgb(0, 255, 0),
            Color32::from_rgb(0, 0, 255),
        );
        let marks = Marks {
            highlights: vec![("*.nfo".to_owned(), green), ("*".to_owned(), blue)],
            skiplist: vec![
                SkipEntry {
                    pattern: "*.bak".to_owned(),
                    compare: SkipCompare::FileName,
                },
                SkipEntry {
                    pattern: "/site/private/*".to_owned(),
                    compare: SkipCompare::FolderPath,
                },
            ],
        };
        let mut palette = Theme::Dark.palette();
        palette.chosen.skipped = Some(red);

        assert_eq!(
            marks.colour_of("info.NFO", "/site", false, &palette),
            Some(green)
        );
        assert_eq!(
            marks.colour_of("file.bin", "/site", false, &palette),
            Some(blue)
        );
        assert_eq!(
            marks.colour_of("old.bak", "/site", false, &palette),
            Some(red)
        );
        assert_eq!(
            marks.colour_of("old.bak", "/site", true, &palette),
            Some(blue),
            "that entry is about files"
        );
        assert_eq!(
            marks.colour_of("secret", "/site/private/", true, &palette),
            Some(red),
            "the path is the folder's and the name"
        );
        // Without a colour for skipped names they are not set apart.
        palette.chosen.skipped = None;
        assert_eq!(
            marks.colour_of("old.bak", "/site", false, &palette),
            Some(blue)
        );
        // Nothing marks anything by default.
        assert_eq!(
            Marks::default().colour_of("old.bak", "/site", false, &Theme::Dark.palette()),
            None
        );
    }
}

//! The Screen page (roadmap step 47): a screen file (`.vscreen`) opened on
//! a tab of its own, as the mock-up the project lead approved: its
//! elements listed down the left (+ Text, + Picture, + Bar), the game's
//! picture in the middle with the screen drawn on it (a click picks an
//! element, a drag moves it), and the picked element's settings on the
//! right. Every change is saved at once, as the clips page's are.
//!
//! `draw` draws a screen over a picture of the game, here and over the
//! game while it plays (`viewport.rs`).

use super::Editor;
use super::properties::{chosen_piece, piece_names};
use super::steps::Steps;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use game::screens::{self, Element, Pin, Screen, Shows};
use std::collections::HashMap;

/// A screen open on its tab.
#[derive(Debug)]
pub(crate) struct OpenScreen {
    /// Its place in the project.
    path: String,
    /// Its name, as game code names it.
    name: String,
    screen: Screen,
    /// The element picked, by its place in the list.
    picked: Option<usize>,
    /// The picked element's name as it's being typed, and why it can't be.
    typed: Option<(String, Option<String>)>,
    /// Earlier and undone versions, for undo and redo.
    steps: Steps<Screen>,
}

impl OpenScreen {
    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    /// What's picked stays within the screen.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.screen) {
            return false;
        }
        self.picked = self.picked.filter(|&at| at < self.screen.elements.len());
        self.typed = None;
        true
    }
}

/// What a screen shows from the game while it plays: the words set on a
/// text and a bar's value and most, by the element's path (`Hud.Gold`).
#[derive(Default)]
pub(super) struct Values<'a> {
    pub(super) texts: Option<&'a std::collections::BTreeMap<String, String>>,
    pub(super) bars: Option<&'a std::collections::BTreeMap<String, (f64, f64)>>,
}

/// The pictures screens show, ready to draw: by picture and piece, its
/// texture and the part of it shown (0 to 1 each way).
pub(super) type Pictures = HashMap<(String, Option<String>), (egui::TextureId, Rect)>;

/// An egui colour from a screen's.
fn ink(rgba: [f32; 4]) -> Color32 {
    let [r, g, b, a] = rgba.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Draws `screen` (called `name`) over the game's picture at `game`, a
/// picture `resolution` game pixels across, each `scale` screen pixels.
/// Pictures come from `pictures` (by picture and piece); texts and bars
/// show what `values` says, or as written. The box each element was drawn
/// in, in order.
pub(super) fn draw(
    ui: &Ui,
    game: Rect,
    resolution: [u32; 2],
    name: &str,
    screen: &Screen,
    pictures: &Pictures,
    values: &Values<'_>,
) -> Vec<Rect> {
    let scale = game.width() / resolution[0].max(1) as f32;
    let painter = ui.painter().with_clip_rect(game);
    let mut boxes = Vec::new();
    for element in &screen.elements {
        let path = format!("{name}.{}", element.name);
        let at = |corner: [f32; 2], size: [f32; 2]| {
            Rect::from_min_size(
                game.min + vec2(corner[0], corner[1]) * scale,
                vec2(size[0], size[1]) * scale,
            )
        };
        let drawn = match &element.shows {
            Shows::Text {
                words,
                text_size,
                colour,
            } => {
                let shown = values
                    .texts
                    .and_then(|t| t.get(&path))
                    .map_or(words.as_str(), String::as_str);
                let font = egui::FontId::proportional((text_size * scale).max(1.0));
                let galley = painter.layout_no_wrap(shown.to_string(), font, ink(*colour));
                let size = [galley.size().x / scale, galley.size().y / scale];
                let (corner, size) = element.placed(resolution, size);
                let rect = at(corner, size);
                painter.galley(rect.min, galley, ink(*colour));
                rect
            }
            Shows::Picture { picture, piece } => {
                let (corner, size) = element.placed(resolution, [0.0, 0.0]);
                let rect = at(corner, size);
                match pictures.get(&(picture.clone(), piece.clone())) {
                    Some((texture, part)) => {
                        egui::Image::new((*texture, rect.size()))
                            .uv(*part)
                            .texture_options(egui::TextureOptions::NEAREST)
                            .paint_at(ui, rect);
                    }
                    None => {
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(size::LINE, colour::TEXT_FAINT),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                rect
            }
            Shows::Bar { fill, back, .. } => {
                let (corner, size) = element.placed(resolution, [0.0, 0.0]);
                let rect = at(corner, size);
                let share = values
                    .bars
                    .and_then(|b| b.get(&path))
                    .map_or(0.65, |(value, most)| {
                        if *most > 0.0 {
                            (value / most).clamp(0.0, 1.0) as f32
                        } else {
                            0.0
                        }
                    });
                painter.rect_filled(rect, 0.0, ink(*back));
                let filled = rect.with_max_x(rect.left() + rect.width() * share);
                painter.rect_filled(filled, 0.0, ink(*fill));
                rect
            }
        };
        boxes.push(drawn);
    }
    boxes
}

impl Editor {
    /// While the game plays, the screens it shows drawn over the game's
    /// picture as the active camera sees it, with what game code set.
    pub(super) fn hud(&mut self, ui: &Ui, view: &super::viewport::View) {
        if !self.running() {
            return;
        }
        let Some(bridge) = &self.game else {
            return;
        };
        let state = bridge.screen_state();
        let screens: Vec<(String, Screen)> = self
            .play
            .screens()
            .iter()
            .filter(|(name, _)| state.shown.contains(name))
            .cloned()
            .collect();
        if screens.is_empty() {
            return;
        }
        let pictures = self.screen_pictures(ui.ctx(), screens.iter().map(|(_, s)| s));
        let per_unit = self.pixels.per_unit.max(1.0);
        let resolution = self.pixels.resolution;
        let half = [
            resolution[0] as f32 / per_unit / 2.0,
            resolution[1] as f32 / per_unit / 2.0,
        ];
        let [x, y] = self.camera.centre;
        let game = Rect::from_two_pos(
            view.screen_of([x - half[0], y + half[1]]),
            view.screen_of([x + half[0], y - half[1]]),
        );
        let values = Values {
            texts: Some(&state.texts),
            bars: Some(&state.bars),
        };
        for (name, screen) in &screens {
            draw(ui, game, resolution, name, screen, &pictures, &values);
        }
    }

    /// The pictures `screens` show, ready to draw: each the whole picture
    /// or the piece named. A missing picture or piece is left out, and
    /// drawn as an outline.
    pub(super) fn screen_pictures<'a>(
        &mut self,
        ctx: &egui::Context,
        screens: impl Iterator<Item = &'a Screen>,
    ) -> Pictures {
        let wanted: Vec<(String, Option<String>)> = screens
            .flat_map(|s| s.elements.iter())
            .filter_map(|e| match &e.shows {
                Shows::Picture { picture, piece } if !picture.is_empty() => {
                    Some((picture.clone(), piece.clone()))
                }
                _ => None,
            })
            .collect();
        let mut found = Pictures::new();
        for (picture, piece) in wanted {
            let Some(id) = AssetId::parse(&picture) else {
                continue;
            };
            let Some((texture, [w, h])) = self.full_texture(ctx, &id) else {
                continue;
            };
            let part = match &piece {
                None => Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Some(name) => {
                    let Some(cut) = self.pieces_of(&picture).iter().find(|p| &p.name == name)
                    else {
                        continue;
                    };
                    let [x, y, pw, ph] = cut.rect().map(|v| v as f32);
                    let [w, h] = [w.max(1) as f32, h.max(1) as f32];
                    Rect::from_min_size(pos2(x / w, y / h), vec2(pw / w, ph / h))
                }
            };
            found.insert((picture, piece), (texture, part));
        }
        found
    }

    /// Opens the screen at `path` in the project on its tab.
    pub(super) fn open_screen(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, screens::MAX_BYTES)
            .and_then(|text| screens::read(&text).map_err(|e| e.0))
        {
            Ok(screen) => {
                self.screen_page = Some(OpenScreen {
                    path: path.to_string(),
                    name,
                    screen,
                    picked: None,
                    typed: None,
                    steps: Steps::default(),
                });
                self.front_screen = true;
                self.front_clips = false;
                self.front_game = false;
                self.front_skeleton = false;
                self.front_settings = false;
                self.front_table = None;
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new screen in the Library's folder, "Screen" (or
    /// "Screen2"…), with a text on it, and opens it.
    pub(super) fn new_screen_file(&mut self) {
        let Some(library) = &mut self.library else {
            return;
        };
        let folder = self.library_panel.folder.clone();
        let extension = screens::EXTENSION;
        let mut name = format!("Screen.{extension}");
        let mut n = 2;
        while library.root().join(&folder).join(&name).exists() {
            name = format!("Screen{n}.{extension}");
            n += 1;
        }
        let full = library.root().join(&folder).join(&name);
        let screen = Screen {
            elements: vec![Element::text("Title")],
        };
        if let Err(why) = std::fs::write(&full, screens::write(&screen)) {
            self.message = Some(format!("Couldn't make {name}: {why}"));
            return;
        }
        library.rescan();
        let path = if folder.is_empty() {
            name.clone()
        } else {
            format!("{folder}/{name}")
        };
        self.message = Some(format!("Made {name}"));
        self.open_screen(&path);
    }

    /// Undoes (`back`) or redoes a change to the open screen, saving it;
    /// what the status bar says.
    pub(super) fn step_screen(&mut self, back: bool) -> String {
        let Some(page) = &mut self.screen_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            self.save_screen();
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open screen at once.
    fn save_screen(&mut self) {
        let (Some(page), Some(library)) = (&self.screen_page, &self.library) else {
            return;
        };
        let full = library.root().join(&page.path);
        if let Err(why) = std::fs::write(&full, screens::write(&page.screen)) {
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
        }
    }

    /// Draws the Screen page over `area`.
    pub(super) fn screen_page(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let shown: Vec<Screen> = self.screen_page.iter().map(|p| p.screen.clone()).collect();
        let pictures = self.screen_pictures(ui.ctx(), shown.iter());
        let picture_choices = self.picture_choices();
        let resolution = self.pixels.resolution;
        // The pieces of the picked element's picture, for its Piece row.
        let picked_picture = self.screen_page.as_ref().and_then(|page| {
            match &page.screen.elements.get(page.picked?)?.shows {
                Shows::Picture { picture, .. } => Some(picture.clone()),
                _ => None,
            }
        });
        let pieces: Vec<String> = picked_picture
            .map(|key| {
                self.pieces_of(&key)
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.screen_page else {
            return;
        };
        let before = page.screen.clone();
        let list_w = size::CLIPS_LIST_W.min(area.width() / 4.0);
        let settings_w = size::CLIPS_SETTINGS_W.min(area.width() / 3.0);
        let list = Rect::from_min_max(area.min, pos2(area.left() + list_w, area.bottom()));
        let settings = Rect::from_min_max(pos2(area.right() - settings_w, area.top()), area.max);
        let middle = Rect::from_min_max(
            pos2(list.right(), area.top()),
            pos2(settings.left(), area.bottom()),
        );
        let line = egui::Stroke::new(size::LINE, colour::LINE);
        ui.painter().vline(list.right(), area.y_range(), line);
        ui.painter().vline(settings.left(), area.y_range(), line);
        element_list(ui, list, page);
        canvas(ui, middle, resolution, page, &pictures);
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("screen settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                settings_card(ui, page, &picture_choices, &pieces);
            });
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.screen != before;
        page.steps.watch(before, &page.screen, settled);
        if changed {
            self.save_screen();
        }
    }
}

/// The elements down the left: a row each (a click picks it), then + Text,
/// + Picture and + Bar.
fn element_list(ui: &mut Ui, area: Rect, page: &mut OpenScreen) {
    let head = crate::ui::frame::column_head(
        ui,
        area,
        "Elements",
        "",
        &page.screen.elements.len().to_string(),
    );
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
    inside.spacing_mut().item_spacing.y = 0.0;
    for (at, element) in page.screen.elements.iter().enumerate() {
        let (row, response) = inside.allocate_exact_size(
            vec2(inside.available_width(), size::TREE_ROW_H),
            Sense::click(),
        );
        let picked = page.picked == Some(at);
        if picked {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::SELECT_ROW);
        } else if response.hovered() {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::ROW_HOVER);
        }
        let kind = match element.shows {
            Shows::Text { .. } => "Text",
            Shows::Picture { .. } => "Picture",
            Shows::Bar { .. } => "Bar",
        };
        let words = row.shrink2(vec2(size::GAP, 0.0));
        widgets::words(
            &inside,
            words,
            Align2::LEFT_CENTER,
            &element.name,
            text::row(),
            colour::TEXT_PRIMARY,
        );
        widgets::words(
            &inside,
            words,
            Align2::RIGHT_CENTER,
            kind,
            text::small(),
            colour::TEXT_META,
        );
        if response.clicked() {
            page.picked = Some(at);
            page.typed = None;
        }
    }
    inside.add_space(size::CARD_GAP);
    let full = page.screen.elements.len() >= screens::MOST_ELEMENTS;
    inside.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size::ROW_GAP, size::ROW_GAP);
        let mut add = None;
        if widgets::dashed_button(ui, "+ Text").clicked() {
            add = Some(Element::text(&page.screen.free_name("Text")));
        }
        if widgets::dashed_button(ui, "+ Picture").clicked() {
            add = Some(Element::picture(&page.screen.free_name("Picture")));
        }
        if widgets::dashed_button(ui, "+ Bar").clicked() {
            add = Some(Element::bar(&page.screen.free_name("Bar")));
        }
        if let Some(mut element) = add.filter(|_| !full) {
            // Each new one a line below the last, so none hides another.
            let below = (page.screen.elements.len() % 10) as f32 * 14.0;
            element.offset = [8.0, 8.0 + below];
            page.screen.elements.push(element);
            page.picked = Some(page.screen.elements.len() - 1);
            page.typed = None;
        }
    });
}

/// The game's picture in the middle, the screen drawn on it: a click
/// picks an element, a drag moves the picked one.
fn canvas(
    ui: &mut Ui,
    area: Rect,
    resolution: [u32; 2],
    page: &mut OpenScreen,
    pictures: &Pictures,
) {
    let room = area.shrink(size::CARD_GAP * 2.0);
    let [w, h] = [resolution[0].max(1) as f32, resolution[1].max(1) as f32];
    let scale = (room.width() / w).min(room.height() / h).max(0.01);
    let game = Rect::from_center_size(room.center(), vec2(w, h) * scale);
    let response = ui.interact(game, ui.id().with("screen canvas"), Sense::click_and_drag());
    ui.painter().rect_filled(game, 0.0, colour::VIEWPORT);
    ui.painter().rect_stroke(
        game,
        0.0,
        egui::Stroke::new(size::LINE, colour::STRONG_LINE),
        egui::StrokeKind::Outside,
    );
    let boxes = draw(
        ui,
        game,
        resolution,
        &page.name,
        &page.screen,
        pictures,
        &Values::default(),
    );
    if let Some(rect) = page.picked.and_then(|at| boxes.get(at)) {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            0.0,
            egui::Stroke::new(size::LINE, colour::ACCENT),
            egui::StrokeKind::Outside,
        );
    }
    // Picked where the press began: a drag has moved on by the time it
    // counts as one.
    if (response.clicked() || response.drag_started())
        && let Some(at) = ui.input(|i| i.pointer.press_origin())
    {
        page.picked = boxes.iter().rposition(|b| b.contains(at));
        page.typed = None;
    }
    if response.dragged()
        && let Some(at) = page.picked
        && let Some(element) = page.screen.elements.get_mut(at)
    {
        let moved = response.drag_delta() / scale;
        let [across, down] = pin_ways(element.pin);
        element.offset[0] = (element.offset[0] + moved.x * across).round();
        element.offset[1] = (element.offset[1] + moved.y * down).round();
    }
}

/// Which way an offset goes for a move right and down, at `pin`: from a
/// right or bottom edge, an offset points the other way.
fn pin_ways(pin: Pin) -> [f32; 2] {
    let across = match pin {
        Pin::TopRight | Pin::Right | Pin::BottomRight => -1.0,
        _ => 1.0,
    };
    let down = match pin {
        Pin::BottomLeft | Pin::Bottom | Pin::BottomRight => -1.0,
        _ => 1.0,
    };
    [across, down]
}

/// The picked element's card: its name, Pinned to, Offset, Size, and what
/// it shows; its ⋯ menu removes it.
fn settings_card(
    ui: &mut Ui,
    page: &mut OpenScreen,
    pictures: &[(String, String)],
    pieces: &[String],
) {
    let Some(at) = page.picked.filter(|at| *at < page.screen.elements.len()) else {
        widgets::sentence(
            ui,
            "Pick an element in the list or on the picture, or add one with + Text, + Picture or + Bar.",
        );
        return;
    };
    let names: Vec<String> = page
        .screen
        .elements
        .iter()
        .map(|e| e.name.clone())
        .collect();
    let element = &mut page.screen.elements[at];
    let mut remove = false;
    let title = element.name.clone();
    let mut renamed = None;
    fields::card_with_menu(
        ui,
        &title,
        |ui| {
            if widgets::menu_row(ui, "Remove the element", "").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "Name", |ui| {
                let field =
                    fields::text_box(ui, "Element's name", &mut typed, "Gold", f32::INFINITY);
                if field.changed() {
                    let wanted = typed.trim();
                    why = if wanted == title {
                        None
                    } else if names.iter().any(|n| n == wanted) {
                        Some(format!("There's an element called {wanted} already."))
                    } else if !game::bridge::usable_action(wanted) {
                        Some("Use letters, digits and _, starting with a letter.".to_string())
                    } else {
                        None
                    };
                }
                field.lost_focus()
            });
            if let Some(why) = &why {
                ui.colored_label(colour::ERROR_TEXT, why);
            }
            if done {
                if why.is_none() && typed.trim() != title {
                    renamed = Some(typed.trim().to_string());
                }
            } else {
                page.typed = Some((typed, why));
            }
            fields::row(ui, "Pinned to", |ui| {
                let mut chosen = Pin::ALL.iter().position(|p| *p == element.pin).unwrap_or(0);
                let words = Pin::ALL.map(Pin::name);
                if fields::dropdown(ui, "Pinned to", &mut chosen, &words, f32::INFINITY) {
                    element.pin = Pin::ALL[chosen];
                }
            });
            let pixels = Number::whole(-f64::from(screens::FURTHEST), f64::from(screens::FURTHEST))
                .unit(" px");
            fields::row(ui, "Offset", |ui| {
                let width = fields::share_of(ui, 2);
                fields::number_box(
                    ui,
                    "Offset across",
                    &mut element.offset[0],
                    &pixels.clone().on(Axis::X),
                    width,
                );
                fields::number_box(
                    ui,
                    "Offset down",
                    &mut element.offset[1],
                    &pixels.clone().on(Axis::Y),
                    width,
                );
            });
            if !matches!(element.shows, Shows::Text { .. }) {
                let sized = Number::whole(1.0, f64::from(screens::FURTHEST)).unit(" px");
                fields::row(ui, "Size", |ui| {
                    let width = fields::share_of(ui, 2);
                    fields::number_box(
                        ui,
                        "Width",
                        &mut element.size[0],
                        &sized.clone().on(Axis::W),
                        width,
                    );
                    fields::number_box(
                        ui,
                        "Height",
                        &mut element.size[1],
                        &sized.clone().on(Axis::H),
                        width,
                    );
                });
            }
            match &mut element.shows {
                Shows::Text {
                    words,
                    text_size,
                    colour: tint,
                } => {
                    fields::row(ui, "Words", |ui| {
                        fields::text_box(ui, "Words", words, "Gold {Score.coins}", f32::INFINITY);
                    });
                    fields::tip_line(
                        ui,
                        "{Score.coins} shows a single module's field, as Veer text does.",
                    );
                    fields::row(ui, "Text size", |ui| {
                        let number = Number::whole(
                            f64::from(screens::TEXT_SIZE.0),
                            f64::from(screens::TEXT_SIZE.1),
                        )
                        .unit(" px");
                        fields::number_box(ui, "Text size", text_size, &number, f32::INFINITY);
                    });
                    fields::row(ui, "Colour", |ui| {
                        fields::colour_box(ui, "Text colour", tint, false);
                    });
                }
                Shows::Picture { picture, piece } => {
                    fields::row(ui, "Picture", |ui| {
                        let mut chosen = pictures
                            .iter()
                            .position(|(key, _)| key == picture)
                            .unwrap_or(0);
                        let words: Vec<&str> =
                            pictures.iter().map(|(_, name)| name.as_str()).collect();
                        if fields::dropdown(ui, "Picture", &mut chosen, &words, f32::INFINITY)
                            && let Some((key, _)) = pictures.get(chosen)
                        {
                            *picture = if key == game::world::NO_PICTURE {
                                String::new()
                            } else {
                                key.clone()
                            };
                            *piece = None;
                        }
                    });
                    if !pieces.is_empty() || piece.is_some() {
                        fields::row(ui, "Piece", |ui| {
                            let (names, mut chosen) = piece_names(pieces, piece.as_deref());
                            if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                                && let Some(now) = chosen_piece(pieces, piece.as_deref(), chosen)
                            {
                                *piece = now;
                            }
                        });
                    }
                }
                Shows::Bar {
                    value,
                    most,
                    fill,
                    back,
                } => {
                    fields::row(ui, "Value", |ui| {
                        fields::text_box(ui, "Bar's value", value, "Player.hp", f32::INFINITY);
                    });
                    fields::row(ui, "Most", |ui| {
                        fields::text_box(ui, "Bar's most", most, "Player.maxHp", f32::INFINITY);
                    });
                    fields::tip_line(
                        ui,
                        "Veer numbers, read every tick: a single module's field, or a number. Empty for a bar code sets.",
                    );
                    fields::row(ui, "Filled", |ui| {
                        fields::colour_box(ui, "Bar's filled colour", fill, false);
                    });
                    fields::row(ui, "Empty", |ui| {
                        fields::colour_box(ui, "Bar's empty colour", back, false);
                    });
                }
            }
            let path = format!("ScreenPart.{}.{}", page.name, title);
            fields::tip_line(ui, &format!("In code: {path}"));
        },
    );
    if let Some(name) = renamed {
        page.screen.elements[at].name = name;
    }
    if remove {
        page.screen.elements.remove(at);
        page.picked = None;
        page.typed = None;
    }
}

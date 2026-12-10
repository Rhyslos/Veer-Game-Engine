//! The Skeleton page (2D bones, step 1): a skeleton file (`.vskeleton`)
//! opened on a tab of its own, as the mock-up the project lead approved:
//! its bones down the left as a tree (+ Bone hangs a new one on the one
//! picked), the skeleton drawn in the middle with its pictures and bones,
//! and the picked bone's card on the right. On the drawing a click picks a
//! bone, dragging the picked bone's end turns it, and dragging its joint
//! moves it; the wheel zooms. A bone that reaches for another is drawn
//! holding its grip, a green cross, and marked → in the list. Every change
//! is saved at once, and undone a drag at a time.

use super::Editor;
use super::properties::{chosen_piece, piece_names};
use super::steps::Steps;
use crate::library::AssetId;
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use game::skeletons::{self, Bend, Bone, Placed, Reach, Skeleton};
use std::collections::HashMap;

/// How far from a handle, in screen pixels, a press still takes it.
const HANDLE_REACH: f32 = 7.0;
/// A handle's size, across, in screen pixels.
const HANDLE: f32 = 9.0;
/// The most and least the drawing is zoomed: screen pixels a game pixel.
const ZOOM: (f32, f32) = (1.0, 24.0);

/// What a drag on the drawing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dragging {
    /// Turns the bone at this place in the list.
    Turn(usize),
    /// Moves its joint.
    Move(usize),
}

/// A skeleton open on its tab.
#[derive(Debug)]
pub(crate) struct OpenSkeleton {
    /// Its place in the project.
    path: String,
    /// Its name, as people see it.
    name: String,
    skeleton: Skeleton,
    /// The bone picked, by its place in the list.
    picked: Option<usize>,
    /// The picked bone's name as it's being typed, and why it can't be.
    typed: Option<(String, Option<String>)>,
    /// Earlier and undone versions, for undo and redo.
    steps: Steps<Skeleton>,
    /// Where the drawing looks, in the skeleton's pixels, and how many
    /// screen pixels a game pixel is: fitted to the skeleton as it opens.
    looking: Option<([f32; 2], f32)>,
    dragging: Option<Dragging>,
}

impl OpenSkeleton {
    /// Its name, for its tab.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// Whether there's a change to undo (`back`) or redo.
    pub(super) fn can_step(&self, back: bool) -> bool {
        self.steps.can(back)
    }

    /// Undoes (`back`) or redoes the last change; whether there was one.
    /// What's picked stays within the skeleton.
    pub(super) fn step(&mut self, back: bool) -> bool {
        if !self.steps.step(back, &mut self.skeleton) {
            return false;
        }
        self.picked = self.picked.filter(|&at| at < self.skeleton.bones.len());
        self.typed = None;
        true
    }
}

/// The pictures a skeleton's bones show, ready to draw: by picture and
/// piece, its texture, the part of it shown (0 to 1 each way) and its size
/// in pixels.
type BonePictures = HashMap<(String, Option<String>), (egui::TextureId, Rect, [f32; 2])>;

impl Editor {
    /// Opens the skeleton at `path` in the project on its tab.
    pub(super) fn open_skeleton(&mut self, path: &str) {
        let Some(library) = &self.library else {
            return;
        };
        let Some(entry) = library.at(path) else {
            return;
        };
        let full = library.full_path(entry);
        let name = entry.stem().to_string();
        match crate::files::read_text(&full, skeletons::MAX_BYTES)
            .and_then(|text| skeletons::read(&text).map_err(|e| e.0))
        {
            Ok(skeleton) => {
                self.skeleton_page = Some(OpenSkeleton {
                    path: path.to_string(),
                    name,
                    skeleton,
                    picked: None,
                    typed: None,
                    steps: Steps::default(),
                    looking: None,
                    dragging: None,
                });
                self.front_table = None;
                self.front_clips = false;
                self.front_game = false;
                self.front_skeleton = false;
                self.front_screen = false;
                self.front_settings = false;
                self.front_skeleton = true;
            }
            Err(why) => self.message = Some(format!("Couldn't open {}: {why}", entry.name())),
        }
    }

    /// Makes a new skeleton in the Library's folder, "Skeleton" (or
    /// "Skeleton2"…), with one bone standing up, and opens it.
    pub(super) fn new_skeleton_file(&mut self) {
        let Some(library) = &mut self.library else {
            return;
        };
        let folder = self.library_panel.folder.clone();
        let extension = skeletons::EXTENSION;
        let mut name = format!("Skeleton.{extension}");
        let mut n = 2;
        while library.root().join(&folder).join(&name).exists() {
            name = format!("Skeleton{n}.{extension}");
            n += 1;
        }
        let full = library.root().join(&folder).join(&name);
        let skeleton = Skeleton {
            bones: vec![Bone::new("Body", None)],
        };
        if let Err(why) = std::fs::write(&full, skeletons::write(&skeleton)) {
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
        self.open_skeleton(&path);
    }

    /// Undoes (`back`) or redoes a change to the open skeleton, saving it;
    /// what the status bar says.
    pub(super) fn step_skeleton(&mut self, back: bool) -> String {
        let Some(page) = &mut self.skeleton_page else {
            return String::new();
        };
        let done = page.step(back);
        let name = page.name.clone();
        if done {
            self.save_skeleton();
        }
        super::steps::said(done, back, &name)
    }

    /// Saves the open skeleton at once.
    fn save_skeleton(&mut self) {
        let (Some(page), Some(library)) = (&self.skeleton_page, &self.library) else {
            return;
        };
        let full = library.root().join(&page.path);
        if let Err(why) = std::fs::write(&full, skeletons::write(&page.skeleton)) {
            self.message = Some(format!("Couldn't save {}: {why}", page.name));
        }
    }

    /// The pictures `skeleton`'s bones show, ready to draw. A missing
    /// picture or piece is left out.
    fn bone_pictures(&mut self, ctx: &egui::Context, skeleton: &Skeleton) -> BonePictures {
        let mut found = BonePictures::new();
        for bone in skeleton.bones.iter().filter(|b| !b.picture.is_empty()) {
            let key = (bone.picture.clone(), bone.piece.clone());
            if found.contains_key(&key) {
                continue;
            }
            let Some(id) = AssetId::parse(&bone.picture) else {
                continue;
            };
            let Some((texture, [w, h])) = self.full_texture(ctx, &id) else {
                continue;
            };
            let [w, h] = [w.max(1) as f32, h.max(1) as f32];
            let (part, size) = match &bone.piece {
                None => (Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), [w, h]),
                Some(name) => {
                    let Some(cut) = self
                        .pieces_of(&bone.picture)
                        .iter()
                        .find(|p| &p.name == name)
                    else {
                        continue;
                    };
                    let [x, y, pw, ph] = cut.rect().map(|v| v as f32);
                    (
                        Rect::from_min_size(pos2(x / w, y / h), vec2(pw / w, ph / h)),
                        [pw, ph],
                    )
                }
            };
            found.insert(key, (texture, part, size));
        }
        found
    }

    /// Draws the Skeleton page over `area`.
    pub(super) fn skeleton_page(&mut self, ui: &mut Ui, area: Rect) {
        ui.painter().rect_filled(area, 0.0, colour::PANEL);
        let Some(shown) = self.skeleton_page.as_ref().map(|p| p.skeleton.clone()) else {
            return;
        };
        let pictures = self.bone_pictures(ui.ctx(), &shown);
        let picture_choices = self.picture_choices();
        let picked_picture = self
            .skeleton_page
            .as_ref()
            .and_then(|page| Some(page.skeleton.bones.get(page.picked?)?.picture.clone()));
        let pieces: Vec<String> = picked_picture
            .map(|key| {
                self.pieces_of(&key)
                    .iter()
                    .map(|p| p.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let Some(page) = &mut self.skeleton_page else {
            return;
        };
        let before = page.skeleton.clone();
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
        bone_list(ui, list, page);
        drawing(ui, middle, page, &pictures);
        let mut side =
            ui.new_child(egui::UiBuilder::new().max_rect(settings.shrink(size::CARD_GAP)));
        egui::ScrollArea::vertical()
            .id_salt("skeleton settings")
            .auto_shrink([false, false])
            .show(&mut side, |ui| {
                bone_card(ui, page, &picture_choices, &pieces);
            });
        // A drag or a field being typed in is one step, noted as it ends.
        let settled = !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused();
        let changed = page.skeleton != before;
        page.steps.watch(before, &page.skeleton, settled);
        if changed {
            self.save_skeleton();
        }
    }
}

/// The bones in the tree's order: each with how deep it hangs, a parent
/// before its children, siblings in the list's order. A bone whose parent
/// is missing is at the top.
fn tree(skeleton: &Skeleton) -> Vec<(usize, usize)> {
    let mut order = Vec::new();
    let parent_of = |bone: &Bone| bone.parent.as_deref().and_then(|p| skeleton.find(p));
    let mut waiting: Vec<(usize, usize)> = (0..skeleton.bones.len())
        .rev()
        .filter(|at| parent_of(&skeleton.bones[*at]).is_none())
        .map(|at| (at, 0))
        .collect();
    while let Some((at, depth)) = waiting.pop() {
        if order.iter().any(|(seen, _)| *seen == at) {
            continue;
        }
        order.push((at, depth));
        let children = (0..skeleton.bones.len())
            .rev()
            .filter(|c| parent_of(&skeleton.bones[*c]) == Some(at));
        waiting.extend(children.map(|c| (c, depth + 1)));
    }
    order
}

/// The bones down the left as a tree (a click picks one), then + Bone,
/// hanging a new bone on the picked one.
fn bone_list(ui: &mut Ui, area: Rect, page: &mut OpenSkeleton) {
    let head = crate::ui::frame::column_head(
        ui,
        area,
        "Bones",
        "",
        &page.skeleton.bones.len().to_string(),
    );
    let mut inside =
        ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(vec2(size::GAP, size::GAP))));
    inside.spacing_mut().item_spacing.y = 0.0;
    for (at, depth) in tree(&page.skeleton) {
        let bone = &page.skeleton.bones[at];
        let (row, response) = inside.allocate_exact_size(
            vec2(inside.available_width(), size::TREE_ROW_H),
            Sense::click(),
        );
        if page.picked == Some(at) {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::SELECT_ROW);
        } else if response.hovered() {
            inside
                .painter()
                .rect_filled(row, size::radius::SMALL, colour::ROW_HOVER);
        }
        let indent = size::GAP + depth as f32 * size::TREE_LEVEL;
        let words = Rect::from_min_max(pos2(row.left() + indent, row.top()), row.max);
        let name = if bone.reach.is_some() {
            format!("{} →", bone.name)
        } else {
            bone.name.clone()
        };
        widgets::words(
            &inside,
            words,
            Align2::LEFT_CENTER,
            &name,
            text::row(),
            colour::TEXT_PRIMARY,
        );
        if response.clicked() {
            page.picked = Some(at);
            page.typed = None;
        }
    }
    inside.add_space(size::CARD_GAP);
    let full = page.skeleton.bones.len() >= skeletons::MOST_BONES;
    if widgets::dashed_button(&mut inside, "+ Bone").clicked() && !full {
        let parent = page
            .picked
            .and_then(|at| page.skeleton.bones.get(at))
            .cloned();
        let name = page.skeleton.free_name("Bone");
        page.skeleton.bones.push(Bone::new(&name, parent.as_ref()));
        page.picked = Some(page.skeleton.bones.len() - 1);
        page.typed = None;
    }
}

/// Where a point of the skeleton is on the screen, looking at `centre`
/// at `zoom` within `room`.
fn on_screen(room: Rect, centre: [f32; 2], zoom: f32, point: [f32; 2]) -> Pos2 {
    room.center() + vec2(point[0] - centre[0], centre[1] - point[1]) * zoom
}

/// The point of the skeleton at `at` on the screen.
fn in_skeleton(room: Rect, centre: [f32; 2], zoom: f32, at: Pos2) -> [f32; 2] {
    let off = (at - room.center()) / zoom;
    [centre[0] + off.x, centre[1] - off.y]
}

/// How far `point` is from the line from `a` to `b`.
fn distance_to_line(point: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let share = ((point - a).dot(along) / along.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);
    (a + along * share).distance(point)
}

/// Where to look and how close, to see all of `skeleton` in `room`.
fn fitted(skeleton: &Skeleton, pictures: &BonePictures, room: Rect) -> ([f32; 2], f32) {
    let rest = skeleton.rest();
    let mut points: Vec<[f32; 2]> = vec![[0.0, 0.0]];
    for (bone, at) in skeleton.bones.iter().zip(&rest) {
        points.extend([at.start, at.end]);
        if let Some((_, _, [w, h])) = pictures.get(&(bone.picture.clone(), bone.piece.clone())) {
            let [x, y] = at.start;
            points.extend([
                [x - bone.pin[0], y + bone.pin[1]],
                [x - bone.pin[0] + w, y + bone.pin[1] - h],
            ]);
        }
    }
    let least = points
        .iter()
        .fold([f32::MAX; 2], |a, p| [a[0].min(p[0]), a[1].min(p[1])]);
    let most = points
        .iter()
        .fold([f32::MIN; 2], |a, p| [a[0].max(p[0]), a[1].max(p[1])]);
    let span = [(most[0] - least[0]).max(8.0), (most[1] - least[1]).max(8.0)];
    let zoom = ((room.width() / span[0]).min(room.height() / span[1]) * 0.7)
        .clamp(ZOOM.0, ZOOM.1)
        .floor()
        .max(ZOOM.0);
    (
        [(least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0],
        zoom,
    )
}

/// The skeleton drawn in the middle: the entity's place as a cross, each
/// bone's picture, then the bones over them, the picked one's joint and
/// end as handles. A click picks a bone, a drag on the picked bone's end
/// turns it, on its joint moves it; the wheel zooms.
fn drawing(ui: &mut Ui, area: Rect, page: &mut OpenSkeleton, pictures: &BonePictures) {
    let room = area.shrink(size::CARD_GAP * 2.0);
    let (centre, mut zoom) = *page
        .looking
        .get_or_insert_with(|| fitted(&page.skeleton, pictures, room));
    let response = ui.interact(
        room,
        ui.id().with("skeleton drawing"),
        Sense::click_and_drag(),
    );
    if response.hovered() {
        let scrolled = ui.input(|i| i.smooth_scroll_delta.y);
        if scrolled != 0.0 {
            zoom = (zoom * (scrolled / 200.0).exp()).clamp(ZOOM.0, ZOOM.1);
            page.looking = Some((centre, zoom));
        }
    }
    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(room, 0.0, colour::VIEWPORT);
    let at = |point: [f32; 2]| on_screen(room, centre, zoom, point);
    // The entity's place: where the skeleton stands.
    let origin = at([0.0, 0.0]);
    let faint = egui::Stroke::new(size::LINE, colour::LINE);
    painter.hline(room.x_range(), origin.y, faint);
    painter.vline(origin.x, room.y_range(), faint);
    let posed = page.skeleton.pose(&HashMap::new());
    let rest = page.skeleton.rest();
    for ((bone, placed), still) in page.skeleton.bones.iter().zip(&posed).zip(&rest) {
        let Some((texture, part, [w, h])) =
            pictures.get(&(bone.picture.clone(), bone.piece.clone()))
        else {
            continue;
        };
        // In its own pose a picture stands as drawn, its pin on the joint;
        // a bone turned by reaching turns it round the pin.
        let joint = at(placed.start);
        let corner = joint - vec2(bone.pin[0], bone.pin[1]) * zoom;
        let rect = Rect::from_min_size(corner, vec2(*w, *h) * zoom);
        let turned = (placed.angle - still.angle).to_radians();
        let pin = vec2(bone.pin[0] / w.max(1.0), bone.pin[1] / h.max(1.0));
        egui::Image::new((*texture, rect.size()))
            .uv(*part)
            .rotate(-turned, pin)
            .texture_options(egui::TextureOptions::NEAREST)
            .paint_at(ui, rect);
    }
    for (index, placed) in posed.iter().enumerate() {
        draw_bone(
            &painter,
            at(placed.start),
            at(placed.end),
            page.picked == Some(index),
        );
    }
    for index in 0..page.skeleton.bones.len() {
        if let Some(grip) = page.skeleton.grip(index, &posed) {
            let held = page.skeleton.bones[index]
                .reach
                .as_ref()
                .map(|r| r.bone.as_str())
                .unwrap_or_default();
            grip_cross(ui, &painter, at(grip), held, page.picked == Some(index));
        }
    }
    if let Some(picked) = page.picked.and_then(|p| posed.get(p)) {
        for spot in [at(picked.start), at(picked.end)] {
            painter.circle(
                spot,
                HANDLE / 2.0,
                colour::PANEL,
                egui::Stroke::new(size::LINE * 1.5, colour::ACCENT),
            );
        }
    }
    // Pressed: a handle of the picked bone, or else the bone nearest.
    if response.drag_started() || response.clicked() {
        let pressed = ui.input(|i| i.pointer.press_origin());
        if let Some(pressed) = pressed {
            page.dragging = None;
            if let Some(index) = page.picked
                && let Some(placed) = posed.get(index)
            {
                if at(placed.end).distance(pressed) <= HANDLE_REACH {
                    page.dragging = Some(Dragging::Turn(index));
                } else if at(placed.start).distance(pressed) <= HANDLE_REACH {
                    page.dragging = Some(Dragging::Move(index));
                }
            }
            if page.dragging.is_none() {
                page.picked = posed
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i, distance_to_line(pressed, at(p.start), at(p.end))))
                    .filter(|(_, far)| *far <= HANDLE_REACH)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
                page.typed = None;
            }
        }
    }
    if response.drag_stopped() {
        page.dragging = None;
    }
    if response.dragged()
        && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
    {
        let point = in_skeleton(room, centre, zoom, pointer);
        match page.dragging {
            Some(Dragging::Turn(index)) => turn_toward(&mut page.skeleton, &posed, index, point),
            Some(Dragging::Move(index)) => move_joint(&mut page.skeleton, &posed, index, point),
            None => {}
        }
    }
}

/// A grip drawn at `spot`: a green cross in a ring, named when its bone
/// is picked.
fn grip_cross(ui: &Ui, painter: &egui::Painter, spot: Pos2, held: &str, picked: bool) {
    let ink = egui::Stroke::new(size::LINE * 1.5, colour::COLLIDER);
    let r = HANDLE * 0.8;
    painter.circle_stroke(spot, r, ink);
    painter.hline((spot.x - r * 1.4)..=(spot.x + r * 1.4), spot.y, ink);
    painter.vline(spot.x, (spot.y - r * 1.4)..=(spot.y + r * 1.4), ink);
    if picked {
        let room = Rect::from_min_size(spot + vec2(r * 2.0, -r * 2.0), vec2(200.0, r * 2.0));
        widgets::words(
            ui,
            room,
            Align2::LEFT_CENTER,
            &format!("grip on {held}"),
            text::row(),
            colour::COLLIDER,
        );
    }
}

/// A bone drawn from `start` to `end`: a narrow wedge with a ring at its
/// joint, in the skeleton's colour, or the accent when picked.
fn draw_bone(painter: &egui::Painter, start: Pos2, end: Pos2, picked: bool) {
    let ink = if picked {
        colour::ACCENT
    } else {
        colour::KIND_SKELETON
    };
    let along = end - start;
    let length = along.length();
    if length > 1.0 {
        let side = vec2(-along.y, along.x) / length * (length * 0.12).clamp(2.0, 6.0);
        let shoulder = start + along * 0.15;
        painter.add(egui::Shape::convex_polygon(
            vec![start, shoulder + side, end, shoulder - side],
            ink.gamma_multiply(0.35),
            egui::Stroke::new(size::LINE, ink),
        ));
    }
    painter.circle_stroke(start, 3.0, egui::Stroke::new(size::LINE, ink));
}

/// Turns the bone at `index` to point at `point`, its turn kept as from
/// its parent's way, in whole degrees.
fn turn_toward(skeleton: &mut Skeleton, posed: &[Placed], index: usize, point: [f32; 2]) {
    let Some(placed) = posed.get(index) else {
        return;
    };
    let way = (point[1] - placed.start[1])
        .atan2(point[0] - placed.start[0])
        .to_degrees();
    let parent_way = skeleton.bones[index]
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .and_then(|p| posed.get(p))
        .map_or(0.0, |p| p.angle);
    let mut turn = (way - parent_way).round();
    turn = (turn + 180.0).rem_euclid(360.0) - 180.0;
    skeleton.bones[index].turn = turn;
}

/// Moves the joint of the bone at `index` to `point`, kept in its
/// parent's way, on whole pixels.
fn move_joint(skeleton: &mut Skeleton, posed: &[Placed], index: usize, point: [f32; 2]) {
    let bone = &skeleton.bones[index];
    let (origin, way) = match bone
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .and_then(|p| posed.get(p))
    {
        Some(parent) => (parent.start, parent.angle),
        None => ([0.0, 0.0], 0.0),
    };
    let off = skeletons::turned([point[0] - origin[0], point[1] - origin[1]], -way);
    skeleton.bones[index].joint = [off[0].round(), off[1].round()];
}

/// The picked bone's card: its name, what it hangs from, its joint,
/// length and turn, its picture, piece and pin, and what it's drawn in
/// front of; its ⋯ menu removes it (its children hang on its parent).
fn bone_card(
    ui: &mut Ui,
    page: &mut OpenSkeleton,
    pictures: &[(String, String)],
    pieces: &[String],
) {
    let Some(at) = page.picked.filter(|at| *at < page.skeleton.bones.len()) else {
        widgets::sentence(
            ui,
            "Pick a bone in the list or on the drawing, or add one with + Bone. Drag a picked bone's end to turn it, its joint to move it. A hand's bone can reach for a grip on another bone, its arm following it. Pictures stand as drawn here, with the bones laid over them; game code turns them with their bones.",
        );
        return;
    };
    let names: Vec<String> = page.skeleton.bones.iter().map(|b| b.name.clone()).collect();
    // Bones it may hang from: not itself, nor any below it.
    let parents: Vec<String> = (0..names.len())
        .filter(|other| !page.skeleton.is_below(*other, at))
        .map(|other| names[other].clone())
        .collect();
    let mut remove = false;
    let mut renamed = None;
    let mut drawn_after: Option<Option<usize>> = None;
    let title = names[at].clone();
    fields::card_with_menu(
        ui,
        &title,
        |ui| {
            if widgets::menu_row(ui, "Remove the bone", "").clicked() {
                remove = true;
                ui.close();
            }
        },
        |ui| {
            let (mut typed, mut why) = page.typed.take().unwrap_or_else(|| (title.clone(), None));
            let done = fields::row(ui, "Name", |ui| {
                let field = fields::text_box(ui, "Bone's name", &mut typed, "Gun", f32::INFINITY);
                if field.changed() {
                    let wanted = typed.trim();
                    why = if wanted == title {
                        None
                    } else if names.iter().any(|n| n == wanted) {
                        Some(format!("There's a bone called {wanted} already."))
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
            let bone = &mut page.skeleton.bones[at];
            fields::row(ui, "Parent", |ui| {
                let mut words: Vec<&str> = vec!["The entity"];
                words.extend(parents.iter().map(String::as_str));
                let now = bone
                    .parent
                    .as_ref()
                    .and_then(|p| parents.iter().position(|n| n == p))
                    .map_or(0, |at| at + 1);
                let mut chosen = now;
                if fields::dropdown(ui, "Parent", &mut chosen, &words, f32::INFINITY)
                    && chosen != now
                {
                    bone.parent = chosen.checked_sub(1).map(|p| parents[p].clone());
                }
            });
            let far = f64::from(skeletons::FURTHEST);
            let pixels = Number::whole(-far, far).unit(" px");
            fields::row(ui, "Joint", |ui| {
                let width = fields::share_of(ui, 2);
                fields::number_box(
                    ui,
                    "Joint across",
                    &mut bone.joint[0],
                    &pixels.clone().on(Axis::X),
                    width,
                );
                fields::number_box(
                    ui,
                    "Joint up",
                    &mut bone.joint[1],
                    &pixels.clone().on(Axis::Y),
                    width,
                );
            });
            fields::row(ui, "Length", |ui| {
                let number = Number::whole(0.0, far).unit(" px");
                fields::number_box(ui, "Length", &mut bone.length, &number, f32::INFINITY);
            });
            fields::row(ui, "Turn", |ui| {
                let number = Number {
                    range: -360.0..=360.0,
                    decimals: 1,
                    speed: 0.5,
                    ..Number::default()
                }
                .unit("°");
                fields::number_box(ui, "Turn", &mut bone.turn, &number, f32::INFINITY);
            });
            fields::row(ui, "Picture", |ui| {
                let mut chosen = pictures
                    .iter()
                    .position(|(key, _)| *key == bone.picture)
                    .unwrap_or(0);
                let words: Vec<&str> = pictures.iter().map(|(_, name)| name.as_str()).collect();
                if fields::dropdown(ui, "Picture", &mut chosen, &words, f32::INFINITY)
                    && let Some((key, _)) = pictures.get(chosen)
                {
                    bone.picture = if key == game::world::NO_PICTURE {
                        String::new()
                    } else {
                        key.clone()
                    };
                    bone.piece = None;
                }
            });
            if !pieces.is_empty() || bone.piece.is_some() {
                fields::row(ui, "Piece", |ui| {
                    let (names, mut chosen) = piece_names(pieces, bone.piece.as_deref());
                    if fields::dropdown(ui, "Piece", &mut chosen, &names, f32::INFINITY)
                        && let Some(now) = chosen_piece(pieces, bone.piece.as_deref(), chosen)
                    {
                        bone.piece = now;
                    }
                });
            }
            fields::row(ui, "Pin", |ui| {
                let width = fields::share_of(ui, 2);
                let number = Number::whole(-far, far).unit(" px");
                fields::number_box(
                    ui,
                    "Pin across",
                    &mut bone.pin[0],
                    &number.clone().on(Axis::X),
                    width,
                );
                fields::number_box(ui, "Pin down", &mut bone.pin[1], &number.on(Axis::Y), width);
            });
            fields::tip_line(
                ui,
                "The pin is the picture's pixel that sits on the joint, from its top left.",
            );
            reach_rows(ui, &mut page.skeleton, at, &names);
            fields::row(ui, "Drawn", |ui| {
                let mut words: Vec<String> = vec!["Behind the rest".to_string()];
                let others: Vec<usize> = (0..names.len()).filter(|o| *o != at).collect();
                words.extend(others.iter().map(|o| format!("In front of {}", names[*o])));
                let now = at
                    .checked_sub(1)
                    .and_then(|before| others.iter().position(|o| *o == before))
                    .map_or(0, |p| p + 1);
                let mut chosen = now;
                let shown: Vec<&str> = words.iter().map(String::as_str).collect();
                if fields::dropdown(ui, "Drawn", &mut chosen, &shown, f32::INFINITY)
                    && chosen != now
                {
                    drawn_after = Some(chosen.checked_sub(1).map(|p| others[p]));
                }
            });
        },
    );
    if let Some(name) = renamed {
        // What hung from it hangs from it by its new name.
        for other in &mut page.skeleton.bones {
            if other.parent.as_deref() == Some(title.as_str()) {
                other.parent = Some(name.clone());
            }
            if let Some(reach) = &mut other.reach
                && reach.bone == title
            {
                reach.bone.clone_from(&name);
            }
        }
        page.skeleton.bones[at].name = name;
    }
    if let Some(after) = drawn_after {
        let bone = page.skeleton.bones.remove(at);
        let place = after.map_or(0, |o| if o > at { o } else { o + 1 });
        page.skeleton.bones.insert(place, bone);
        page.picked = Some(place);
    }
    if remove {
        let bone = page.skeleton.bones.remove(at);
        for other in &mut page.skeleton.bones {
            if other.parent.as_deref() == Some(bone.name.as_str()) {
                other.parent.clone_from(&bone.parent);
            }
            if other.reach.as_ref().is_some_and(|r| r.bone == bone.name) {
                other.reach = None;
            }
        }
        page.picked = None;
        page.typed = None;
    }
}

/// The bones the bone at `at` may reach for: none that turn with the
/// arm that reaches (it and its parent, and all below them).
fn reachable(skeleton: &Skeleton, at: usize) -> Vec<usize> {
    let turning = skeleton.bones[at]
        .parent
        .as_deref()
        .and_then(|p| skeleton.find(p))
        .unwrap_or(at);
    (0..skeleton.bones.len())
        .filter(|other| !skeleton.is_below(*other, turning))
        .collect()
}

/// The picked bone's reaching: what it reaches for (or nothing), and
/// while it reaches, its grip on that bone and which way its elbow bends,
/// with a line saying what turns.
fn reach_rows(ui: &mut Ui, skeleton: &mut Skeleton, at: usize, names: &[String]) {
    let choices = reachable(skeleton, at);
    let parent = skeleton.bones[at].parent.clone();
    let bone = &mut skeleton.bones[at];
    fields::row(ui, "Reaches for", |ui| {
        let mut words: Vec<&str> = vec!["Nothing"];
        words.extend(choices.iter().map(|c| names[*c].as_str()));
        let now = bone
            .reach
            .as_ref()
            .and_then(|r| choices.iter().position(|c| names[*c] == r.bone))
            .map_or(0, |p| p + 1);
        let mut chosen = now;
        if fields::dropdown(ui, "Reaches for", &mut chosen, &words, f32::INFINITY) && chosen != now
        {
            bone.reach = chosen.checked_sub(1).map(|c| Reach {
                bone: names[choices[c]].clone(),
                grip: bone.reach.as_ref().map_or([0.0, 0.0], |r| r.grip),
                bend: bone.reach.as_ref().map_or(Bend::Down, |r| r.bend),
            });
        }
    });
    let Some(reach) = &mut bone.reach else {
        return;
    };
    let far = f64::from(skeletons::FURTHEST);
    let number = Number::whole(-far, far).unit(" px");
    fields::row(ui, "Grip", |ui| {
        let width = fields::share_of(ui, 2);
        fields::number_box(
            ui,
            "Grip along",
            &mut reach.grip[0],
            &number.clone().on(Axis::X),
            width,
        );
        fields::number_box(
            ui,
            "Grip across",
            &mut reach.grip[1],
            &number.clone().on(Axis::Y),
            width,
        );
    });
    if parent.is_some() {
        fields::row(ui, "Elbow", |ui| {
            let words = ["Bends up", "Bends down"];
            let mut chosen = usize::from(reach.bend == Bend::Down);
            if fields::dropdown(ui, "Elbow", &mut chosen, &words, f32::INFINITY) {
                reach.bend = if chosen == 0 { Bend::Up } else { Bend::Down };
            }
        });
    }
    let tip = match &parent {
        Some(up) => format!(
            "This bone and {up} turn so its end reaches the grip, wherever {} points.",
            reach.bone
        ),
        None => format!(
            "This bone turns to point at the grip, wherever {} points.",
            reach.bone
        ),
    };
    fields::tip_line(ui, &tip);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bone(name: &str, parent: Option<&str>) -> Bone {
        Bone {
            parent: parent.map(str::to_string),
            ..Bone::new(name, None)
        }
    }

    #[test]
    fn the_tree_lists_parents_before_their_children() {
        let skeleton = Skeleton {
            bones: vec![
                bone("Arm", Some("Body")),
                bone("Body", None),
                bone("Hand", Some("Arm")),
                bone("Head", Some("Body")),
                bone("Lost", Some("Nobody")),
            ],
        };
        let names: Vec<(&str, usize)> = tree(&skeleton)
            .into_iter()
            .map(|(at, depth)| (skeleton.bones[at].name.as_str(), depth))
            .collect();
        assert_eq!(
            names,
            [
                ("Body", 0),
                ("Arm", 1),
                ("Hand", 2),
                ("Head", 1),
                ("Lost", 0)
            ]
        );
    }

    #[test]
    fn dragging_an_end_turns_a_bone_from_its_parents_way() {
        let body = Bone {
            length: 10.0,
            ..Bone::new("Body", None)
        };
        let arm = Bone::new("Arm", Some(&body));
        let mut skeleton = Skeleton {
            bones: vec![body, arm],
        };
        let posed = skeleton.rest();
        // The arm starts at the body's top, pointing up with it; dragged to
        // its right, it turns a quarter clockwise from the body's way.
        turn_toward(&mut skeleton, &posed, 1, [5.0, 10.0]);
        assert_eq!(skeleton.bones[1].turn, -90.0);
    }

    #[test]
    fn a_bone_may_reach_only_for_bones_that_dont_turn_with_its_arm() {
        let skeleton = Skeleton {
            bones: vec![
                bone("Body", None),
                bone("Upper", Some("Body")),
                bone("Fore", Some("Upper")),
                bone("Gun", Some("Body")),
                bone("Hand", Some("Fore")),
            ],
        };
        // The forearm turns with the upper arm: neither, nor the hand
        // below them, can be held.
        let names: Vec<&str> = reachable(&skeleton, 2)
            .into_iter()
            .map(|at| skeleton.bones[at].name.as_str())
            .collect();
        assert_eq!(names, ["Body", "Gun"]);
    }

    #[test]
    fn dragging_a_joint_keeps_it_in_its_parents_way() {
        let body = Bone {
            length: 10.0,
            ..Bone::new("Body", None)
        };
        let arm = Bone::new("Arm", Some(&body));
        let mut skeleton = Skeleton {
            bones: vec![body, arm],
        };
        let posed = skeleton.rest();
        // The body points up: 3 to the right of its start is 3 down its
        // own across.
        move_joint(&mut skeleton, &posed, 1, [3.0, 4.0]);
        assert_eq!(skeleton.bones[1].joint, [4.0, -3.0]);
    }
}

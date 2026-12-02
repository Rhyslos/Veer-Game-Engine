//! Cutting a picture into pieces: a pop-up over the editor showing the
//! picture with a grid over it, and the grid's settings (each cell's size,
//! where the first starts, the gap between cells). Cut keeps the pieces in
//! the picture's sidecar, named after the picture in reading order
//! ("knight 1", "knight 2"…), leaving out empty cells; a look can then
//! show one piece instead of the whole picture.

use super::Editor;
use super::library_panel::read_picture;
use crate::library::{Entry, Grid, MOST_PIECES, Piece};
use crate::ui::fields::{self, Axis, Number};
use crate::ui::theme::{colour, size, text};
use crate::ui::widgets;
use eframe::egui::{self, Rect, Stroke, vec2};

/// A picture being cut, while the pop-up is open.
pub(super) struct Cutting {
    /// The picture's place in the Library, and its name without its
    /// extension (each piece is named after it).
    path: String,
    stem: String,
    /// The picture, to draw and to tell which cells are empty.
    picture: image::RgbaImage,
    texture: egui::TextureHandle,
    /// The grid as set so far.
    grid: Grid,
    /// Whether cells with nothing in them are left out.
    skip_empty: bool,
}

/// What the pop-up asked for this frame.
enum Asked {
    Nothing,
    Cut,
    Uncut,
    Close,
}

impl Editor {
    /// Opens the pop-up to cut the picture `entry`.
    pub(super) fn start_cutting(&mut self, ctx: &egui::Context, entry: &Entry) {
        let Some(library) = &self.library else {
            return;
        };
        let picture = match read_picture(&library.full_path(entry)) {
            Ok(picture) => picture,
            Err(why) => {
                self.message = Some(format!("Couldn't open {}'s atlas: {why}", entry.name()));
                return;
            }
        };
        let size = [picture.width() as usize, picture.height() as usize];
        let texture = ctx.load_texture(
            format!("cutting {}", entry.path),
            egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw()),
            egui::TextureOptions::NEAREST,
        );
        let grid = entry
            .grid
            .unwrap_or_else(|| first_grid([picture.width(), picture.height()]));
        self.cutting = Some(Cutting {
            path: entry.path.clone(),
            stem: entry.stem().to_string(),
            picture,
            texture,
            grid,
            skip_empty: true,
        });
    }

    /// Draws the pop-up while a picture is being cut.
    pub(super) fn cut_picture(&mut self, ctx: &egui::Context) {
        let Some(cutting) = &mut self.cutting else {
            return;
        };
        let pieces = pieces_of(cutting);
        let frame = egui::Frame::new()
            .fill(colour::RIBBON)
            .stroke(Stroke::new(size::LINE, colour::STRONG_LINE))
            .corner_radius(egui::CornerRadius::same(size::radius::CARD))
            .inner_margin(egui::Margin::same(size::DIALOG_PAD as i8));
        let mut asked = Asked::Nothing;
        let modal = egui::Modal::new(egui::Id::new("cut picture"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(size::DIALOG_W);
                ui.spacing_mut().item_spacing.y = size::GAP;
                widgets::label(ui, &format!("Atlas: {}", cutting.stem), text::card_name(), colour::TEXT_EMPHASIS);
                widgets::sentence(
                    ui,
                    "Mark out the picture's pieces with a grid: each cell is a piece, named after the picture in reading order. A look can then show one piece. The picture itself is never changed.",
                );
                let (board, _) = ui.allocate_exact_size(vec2(size::DIALOG_W, size::CUT_BOARD_H), egui::Sense::hover());
                draw_board(ui, board, cutting, &pieces);
                fields::row(ui, "Cell size", |ui| {
                    let width = fields::share_of(ui, 2);
                    let number = Number::whole(1.0, 8192.0).unit(" px");
                    fields::number_box(ui, "Cell width", &mut cutting.grid.cell[0], &number.clone().on(Axis::W), width);
                    fields::number_box(ui, "Cell height", &mut cutting.grid.cell[1], &number.on(Axis::H), width);
                });
                fields::row(ui, "Start at", |ui| {
                    let width = fields::share_of(ui, 2);
                    let number = Number::whole(0.0, 8192.0).unit(" px");
                    fields::number_box(ui, "Start across", &mut cutting.grid.offset[0], &number.clone().on(Axis::X), width);
                    fields::number_box(ui, "Start down", &mut cutting.grid.offset[1], &number.on(Axis::Y), width);
                });
                fields::row(ui, "Gap", |ui| {
                    let width = fields::share_of(ui, 2);
                    let number = Number::whole(0.0, 8192.0).unit(" px");
                    fields::number_box(ui, "Gap across", &mut cutting.grid.gap[0], &number.clone().on(Axis::X), width);
                    fields::number_box(ui, "Gap down", &mut cutting.grid.gap[1], &number.on(Axis::Y), width);
                });
                fields::row(ui, "Empty cells", |ui| {
                    fields::checkbox(ui, "Leave out empty cells", &mut cutting.skip_empty);
                    widgets::label(ui, "Leave them out", text::row(), colour::TEXT_LABEL);
                });
                ui.add_space(size::GAP);
                ui.horizontal(|ui| {
                    if widgets::plain(ui, "No atlas").on_hover_text("Forget the pieces: the picture is shown whole again").clicked() {
                        asked = Asked::Uncut;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0 * size::GAP;
                        let cut = match pieces.len() {
                            0 => "Keep".to_string(),
                            1 => "Keep 1 piece".to_string(),
                            n => format!("Keep {n} pieces"),
                        };
                        let can = !pieces.is_empty() && pieces.len() <= MOST_PIECES;
                        if ui.add_enabled_ui(can, |ui| widgets::primary(ui, &cut)).inner.clicked() {
                            asked = Asked::Cut;
                        }
                        if widgets::plain(ui, "Cancel").clicked() {
                            asked = Asked::Close;
                        }
                    });
                });
            });
        if modal.should_close() && matches!(asked, Asked::Nothing) {
            asked = Asked::Close;
        }
        let (path, stem) = (cutting.path.clone(), cutting.stem.clone());
        let grid = cutting.grid;
        match asked {
            Asked::Nothing => {}
            Asked::Close => self.cutting = None,
            Asked::Cut | Asked::Uncut => {
                let cut = matches!(asked, Asked::Cut);
                let (grid, pieces) = if cut {
                    (Some(grid), pieces)
                } else {
                    (None, Vec::new())
                };
                let count = pieces.len();
                if let Some(library) = &mut self.library {
                    self.message = Some(match library.set_cut(&path, grid, pieces) {
                        Ok(()) if cut => format!("{stem} is an atlas of {count} pieces"),
                        Ok(()) => format!("{stem} is no longer an atlas"),
                        Err(why) => format!("Couldn't keep {stem}'s atlas: {why}"),
                    });
                }
                self.cutting = None;
            }
        }
    }
}

/// The picture, as large as fits on the board in whole steps, with the
/// grid's pieces outlined over it.
fn draw_board(ui: &egui::Ui, board: Rect, cutting: &Cutting, pieces: &[Piece]) {
    let painter = ui.painter().with_clip_rect(board);
    painter.rect_filled(
        board,
        egui::CornerRadius::same(size::radius::TAB),
        colour::VIEWPORT,
    );
    let (w, h) = (
        cutting.picture.width() as f32,
        cutting.picture.height() as f32,
    );
    let fit = ((board.width() - 16.0) / w).min((board.height() - 16.0) / h);
    let zoom = if fit >= 1.0 { fit.floor() } else { fit };
    let shown = Rect::from_center_size(board.center(), vec2(w, h) * zoom);
    egui::Image::new((cutting.texture.id(), shown.size())).paint_at(ui, shown);
    let line = Stroke::new(size::LINE, colour::ACCENT);
    for piece in pieces {
        let rect = Rect::from_min_size(
            shown.min + vec2(piece.x as f32, piece.y as f32) * zoom,
            vec2(piece.w as f32, piece.h as f32) * zoom,
        );
        painter.rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
    }
    let count = format!(
        "{} × {} px",
        cutting.picture.width(),
        cutting.picture.height()
    );
    let corner = Rect::from_min_size(board.min + vec2(8.0, 4.0), vec2(board.width(), 16.0));
    widgets::words(
        ui,
        corner,
        egui::Align2::LEFT_CENTER,
        &count,
        text::small(),
        colour::TEXT_META,
    );
}

/// The pieces the grid cuts the picture into now.
fn pieces_of(cutting: &Cutting) -> Vec<Piece> {
    let picture = &cutting.picture;
    let size = [picture.width(), picture.height()];
    grid_pieces(size, &cutting.grid, &cutting.stem, |rect| {
        cutting.skip_empty && is_empty(picture, rect)
    })
}

/// A grid to start with: 16-pixel cells where the picture is a whole
/// number of them, otherwise the whole picture as one cell.
pub(super) fn first_grid(size: [u32; 2]) -> Grid {
    let cell =
        if size[0].is_multiple_of(16) && size[1].is_multiple_of(16) && size[0] > 0 && size[1] > 0 {
            [16, 16]
        } else {
            [size[0].max(1), size[1].max(1)]
        };
    Grid {
        cell,
        offset: [0, 0],
        gap: [0, 0],
    }
}

/// The pieces `grid` cuts a picture `size` pixels into: every whole cell
/// inside the picture, row by row from the top, named `stem 1`, `stem 2`
/// and on, leaving out those `skip` says to. At most [`MOST_PIECES`] + 1,
/// so too many can be told apart from just enough.
pub(super) fn grid_pieces(
    size: [u32; 2],
    grid: &Grid,
    stem: &str,
    skip: impl Fn([u32; 4]) -> bool,
) -> Vec<Piece> {
    let [cw, ch] = grid.cell;
    if cw == 0 || ch == 0 {
        return Vec::new();
    }
    let step_x = u64::from(cw) + u64::from(grid.gap[0]);
    let step_y = u64::from(ch) + u64::from(grid.gap[1]);
    let mut pieces = Vec::new();
    let mut y = u64::from(grid.offset[1]);
    while y + u64::from(ch) <= u64::from(size[1]) {
        let mut x = u64::from(grid.offset[0]);
        while x + u64::from(cw) <= u64::from(size[0]) {
            let rect = [x as u32, y as u32, cw, ch];
            if !skip(rect) {
                pieces.push(Piece {
                    name: format!("{stem} {}", pieces.len() + 1),
                    x: rect[0],
                    y: rect[1],
                    w: cw,
                    h: ch,
                });
                if pieces.len() > MOST_PIECES {
                    return pieces;
                }
            }
            x += step_x;
        }
        y += step_y;
    }
    pieces
}

/// Whether every pixel of `rect` in `picture` is wholly see-through.
pub(super) fn is_empty(picture: &image::RgbaImage, rect: [u32; 4]) -> bool {
    let [x, y, w, h] = rect;
    (y..y.saturating_add(h).min(picture.height())).all(|py| {
        (x..x.saturating_add(w).min(picture.width())).all(|px| picture.get_pixel(px, py).0[3] == 0)
    })
}

#[cfg(test)]
#[path = "cut_picture_tests.rs"]
mod tests;

//! The colour picker a colour's box opens, in the design's look: a square
//! of the hue's shades (lighter across, darker down), a strip of hues, a
//! strip of see-through, the colour as hex and its see-through in percent,
//! and a row of ready-made swatches.

use super::fields::{self, Number};
use super::theme::{colour, size};
use eframe::egui::{
    self, Color32, CornerRadius, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};

/// The ready-made swatches: white, greys, black, then the hues.
const SWATCHES: [[u8; 3]; 12] = [
    [0xff, 0xff, 0xff],
    [0xc0, 0xc0, 0xc0],
    [0x80, 0x80, 0x80],
    [0x20, 0x20, 0x20],
    [0xe5, 0x48, 0x4d],
    [0xf0, 0x8c, 0x3c],
    [0xf2, 0xc9, 0x4c],
    [0x4f, 0xc2, 0x8a],
    [0x3f, 0xc1, 0xc9],
    [0x5c, 0x9c, 0xff],
    [0x9b, 0x7b, 0xf0],
    [0xe0, 0x6c, 0xc4],
];

/// A colour as hue, shade and brightness (each 0 to 1), with its
/// see-through. Kept between frames, so a grey doesn't forget its hue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Hsva {
    pub(crate) h: f32,
    pub(crate) s: f32,
    pub(crate) v: f32,
    pub(crate) a: f32,
}

/// `rgba` (each 0 to 1) as hue, shade and brightness.
pub(crate) fn to_hsva(rgba: [f32; 4]) -> Hsva {
    let [r, g, b, a] = rgba.map(|c| {
        if c.is_finite() {
            c.clamp(0.0, 1.0)
        } else {
            0.0
        }
    });
    let most = r.max(g).max(b);
    let least = r.min(g).min(b);
    let range = most - least;
    let h = if range <= f32::EPSILON {
        0.0
    } else if most == r {
        ((g - b) / range).rem_euclid(6.0) / 6.0
    } else if most == g {
        ((b - r) / range + 2.0) / 6.0
    } else {
        ((r - g) / range + 4.0) / 6.0
    };
    let s = if most <= f32::EPSILON {
        0.0
    } else {
        range / most
    };
    Hsva { h, s, v: most, a }
}

/// `hsva` as red, green, blue and see-through, each 0 to 1.
pub(crate) fn to_rgba(hsva: Hsva) -> [f32; 4] {
    let h = hsva.h.rem_euclid(1.0) * 6.0;
    let s = hsva.s.clamp(0.0, 1.0);
    let v = hsva.v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m, hsva.a.clamp(0.0, 1.0)]
}

/// `rgba` as `#RRGGBB`.
pub(crate) fn hex_of(rgba: [f32; 4]) -> String {
    let [r, g, b, _] = rgba.map(byte);
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// A typed hex colour (`#RGB`, `#RRGGBB`, with or without the `#`) as red,
/// green and blue, each 0 to 1.
pub(crate) fn read_hex(typed: &str) -> Option<[f32; 3]> {
    let digits = typed.trim().trim_start_matches('#');
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    let value = u32::from_str_radix(&long, 16).ok()?;
    Some([value >> 16, value >> 8, value].map(|c| (c & 0xff) as f32 / 255.0))
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn shown(rgba: [f32; 4]) -> Color32 {
    let [r, g, b, a] = rgba.map(byte);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// The picker for `rgba`, its state kept under `id`. Whether it changed.
pub(crate) fn picker(ui: &mut Ui, id: egui::Id, rgba: &mut [f32; 4]) -> bool {
    let state_id = id.with("hsva");
    let mut hsva = ui
        .data(|d| d.get_temp::<Hsva>(state_id))
        .filter(|kept| close(to_rgba(*kept), *rgba))
        .unwrap_or_else(|| to_hsva(*rgba));
    let width = size::PICKER_W;
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = size::GAP;
    let mut changed = false;
    changed |= shade_square(ui, &mut hsva, width);
    changed |= hue_strip(ui, &mut hsva, width);
    changed |= see_through_strip(ui, &mut hsva, width);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = size::GAP;
        let hex_id = id.with("hex");
        let mut typed = ui
            .data(|d| d.get_temp::<String>(hex_id))
            .unwrap_or_else(|| hex_of(to_rgba(hsva)));
        let field_w = width - size::PICKER_ALPHA_W - size::GAP;
        let r = fields::text_box(ui, "Hex", &mut typed, "#FFFFFF", field_w);
        if r.has_focus() {
            ui.data_mut(|d| d.insert_temp(hex_id, typed.clone()));
            if let Some([red, green, blue]) = read_hex(&typed) {
                let next = Hsva {
                    a: hsva.a,
                    ..to_hsva([red, green, blue, 1.0])
                };
                if !close(to_rgba(next), to_rgba(hsva)) {
                    hsva = next;
                    changed = true;
                }
            }
        } else {
            ui.data_mut(|d| d.remove::<String>(hex_id));
        }
        let mut percent = (hsva.a * 100.0).round();
        let r = fields::number_box(
            ui,
            "See-through",
            &mut percent,
            &Number::whole(0.0, 100.0).unit("%"),
            size::PICKER_ALPHA_W,
        );
        if r.changed() {
            hsva.a = percent / 100.0;
            changed = true;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(size::PICKER_SWATCH_GAP, size::PICKER_SWATCH_GAP);
        for [r, g, b] in SWATCHES {
            let rgb = [r, g, b].map(|c| f32::from(c) / 255.0);
            let (rect, response) = ui.allocate_exact_size(
                vec2(size::PICKER_SWATCH, size::PICKER_SWATCH),
                Sense::click(),
            );
            let hex = hex_of([rgb[0], rgb[1], rgb[2], 1.0]);
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &hex));
            #[cfg(test)]
            super::test_window::note(&response, &hex);
            let lit = hex == hex_of(to_rgba(hsva));
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(size::radius::SMALL),
                Color32::from_rgb(r, g, b),
            );
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(size::radius::SMALL),
                Stroke::new(
                    if lit { 2.0 } else { size::LINE },
                    if lit {
                        colour::ACCENT
                    } else if response.hovered() {
                        colour::TEXT_META
                    } else {
                        colour::STRONG_LINE
                    },
                ),
                StrokeKind::Outside,
            );
            if response.clicked() {
                hsva = Hsva {
                    a: hsva.a,
                    ..to_hsva([rgb[0], rgb[1], rgb[2], 1.0])
                };
                changed = true;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(state_id, hsva));
    if changed {
        *rgba = to_rgba(hsva);
    }
    changed
}

/// Whether two colours are the same to the byte.
fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.map(byte) == b.map(byte)
}

/// A rectangle drawn with a colour at each corner, blended between them.
fn blend(rect: Rect, [top_left, top_right, bottom_right, bottom_left]: [Color32; 4]) -> Shape {
    let mut mesh = Mesh::default();
    for (at, colour) in [
        (rect.left_top(), top_left),
        (rect.right_top(), top_right),
        (rect.right_bottom(), bottom_right),
        (rect.left_bottom(), bottom_left),
    ] {
        mesh.colored_vertex(at, colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    Shape::mesh(mesh)
}

/// Where along `rect` a pointer at `at` is, each way, from 0 to 1.
fn along(rect: Rect, at: Pos2) -> [f32; 2] {
    [
        ((at.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
        ((at.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0),
    ]
}

/// A small ring showing where a colour is.
fn ring(ui: &Ui, at: Pos2) {
    let painter = ui.painter();
    painter.circle_stroke(at, 5.0, Stroke::new(2.0, Color32::WHITE));
    painter.circle_stroke(at, 6.5, Stroke::new(1.0, Color32::from_black_alpha(160)));
}

/// The square of the hue's shades: lighter to the right, darker down.
fn shade_square(ui: &mut Ui, hsva: &mut Hsva, width: f32) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, size::PICKER_SQUARE_H), Sense::drag());
    let pure = shown(to_rgba(Hsva {
        h: hsva.h,
        s: 1.0,
        v: 1.0,
        a: 1.0,
    }));
    let painter = ui.painter();
    painter.add(blend(rect, [Color32::WHITE, pure, pure, Color32::WHITE]));
    painter.add(blend(
        rect,
        [
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            Color32::BLACK,
            Color32::BLACK,
        ],
    ));
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(size::LINE, colour::STRONG_LINE),
        StrokeKind::Outside,
    );
    let mut changed = false;
    if let Some(at) = response.interact_pointer_pos() {
        let [x, y] = along(rect, at);
        (hsva.s, hsva.v) = (x, 1.0 - y);
        changed = true;
    }
    ring(
        ui,
        pos2(
            rect.left() + hsva.s * rect.width(),
            rect.top() + (1.0 - hsva.v) * rect.height(),
        ),
    );
    changed
}

/// The strip of hues, red round to red.
fn hue_strip(ui: &mut Ui, hsva: &mut Hsva, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::PICKER_STRIP_H), Sense::drag());
    let painter = ui.painter();
    let parts = 6;
    for n in 0..parts {
        let from = n as f32 / parts as f32;
        let to = (n + 1) as f32 / parts as f32;
        let hue = |h: f32| {
            shown(to_rgba(Hsva {
                h,
                s: 1.0,
                v: 1.0,
                a: 1.0,
            }))
        };
        let piece = Rect::from_min_max(
            pos2(rect.left() + from * rect.width(), rect.top()),
            pos2(rect.left() + to * rect.width(), rect.bottom()),
        );
        painter.add(blend(piece, [hue(from), hue(to), hue(to), hue(from)]));
    }
    let mut changed = false;
    if let Some(at) = response.interact_pointer_pos() {
        hsva.h = along(rect, at)[0].min(0.9999);
        changed = true;
    }
    ring(
        ui,
        pos2(rect.left() + hsva.h * rect.width(), rect.center().y),
    );
    changed
}

/// The strip of see-through: from none of the colour to all of it, over
/// a checked ground so the see-through shows.
fn see_through_strip(ui: &mut Ui, hsva: &mut Hsva, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::PICKER_STRIP_H), Sense::drag());
    let painter = ui.painter();
    let check = size::PICKER_STRIP_H / 2.0;
    let mut x = rect.left();
    let mut n = 0;
    while x < rect.right() {
        for row in 0..2 {
            let light = (n + row) % 2 == 0;
            let cell = Rect::from_min_size(
                pos2(x, rect.top() + row as f32 * check),
                vec2(check.min(rect.right() - x), check),
            );
            painter.rect_filled(
                cell,
                0.0,
                if light {
                    colour::TEXT_FAINT
                } else {
                    colour::FIELD
                },
            );
        }
        x += check;
        n += 1;
    }
    let solid = to_rgba(Hsva { a: 1.0, ..*hsva });
    let clear = shown([solid[0], solid[1], solid[2], 0.0]);
    let full = shown(solid);
    painter.add(blend(rect, [clear, full, full, clear]));
    let mut changed = false;
    if let Some(at) = response.interact_pointer_pos() {
        hsva.a = along(rect, at)[0];
        changed = true;
    }
    ring(
        ui,
        pos2(rect.left() + hsva.a * rect.width(), rect.center().y),
    );
    changed
}

#[cfg(test)]
#[path = "colour_picker_tests.rs"]
mod tests;

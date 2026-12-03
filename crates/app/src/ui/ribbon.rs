//! The ribbon under the tab bar: groups of buttons side by side, each
//! with its label underneath and a line after it, and the Play group
//! pushed to the right end. A group holds large buttons (an icon over a
//! word) and small rows (an icon and a word, two or three stacked).

use super::icons::{self, Icon};
use super::theme::{colour, size, text};
use super::widgets::{width_of, words};
use eframe::egui::{
    Align, Align2, CornerRadius, Layout, Rect, Response, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    WidgetType, pos2, vec2,
};

/// A group of the ribbon at the cursor of `ribbon` (a left-to-right row
/// filling the ribbon's band): `add` puts its buttons in, and its
/// `label` goes underneath, with a line after it. With no label, as
/// Solis's grid group, its rows take the whole height.
pub(crate) fn group(ribbon: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let band = ribbon.max_rect();
    let left = ribbon.cursor().min.x;
    let label_top = if label.is_empty() {
        band.bottom() - size::RIBBON_TOP_PAD
    } else {
        band.bottom() - size::RIBBON_LABEL_H - size::RIBBON_TOP_PAD
    };
    let body = Rect::from_min_max(
        pos2(
            left + size::RIBBON_GROUP_PAD,
            band.top() + size::RIBBON_TOP_PAD,
        ),
        pos2(band.right().max(left + size::RIBBON_GROUP_PAD), label_top),
    );
    let mut inside = ribbon.new_child(
        UiBuilder::new()
            .max_rect(body)
            .layout(Layout::left_to_right(Align::Min)),
    );
    inside.spacing_mut().item_spacing = vec2(size::RIBBON_GAP, 0.0);
    add(&mut inside);
    let used = inside.min_rect();
    let label_w = width_of(ribbon, label, text::ribbon_label());
    let right = used.right().max(left + size::RIBBON_GROUP_PAD + label_w) + size::RIBBON_GROUP_PAD;
    let label_room =
        Rect::from_x_y_ranges(left..=right, label_top..=(label_top + size::RIBBON_LABEL_H));
    words(
        ribbon,
        label_room,
        Align2::CENTER_CENTER,
        label,
        text::ribbon_label(),
        colour::TEXT_META,
    );
    let line = band.shrink2(vec2(0.0, 8.0)).y_range();
    ribbon
        .painter()
        .vline(right + 0.5, line, Stroke::new(size::LINE, colour::LINE));
    ribbon.allocate_rect(
        Rect::from_x_y_ranges(left..=(right + size::LINE), band.y_range()),
        Sense::hover(),
    );
}

/// A large button: `icon` over `label`. Lit with the accent while `on`,
/// faint while `ribbon` is disabled.
pub(crate) fn big(ui: &mut Ui, icon: Icon, label: &str, on: bool) -> Response {
    let [least_w, height] = size::RIBBON_BIG;
    let width = least_w.max(width_of(ui, label, text::ribbon_label()) + 2.0 * size::RIBBON_BIG_PAD);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, on, label));
    if ui.is_rect_visible(rect) {
        let radius = CornerRadius::same(size::radius::TAB);
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if on {
            ui.painter()
                .rect_filled(rect, radius, colour::ACTIVE_BUTTON);
            colour::TEXT_EMPHASIS
        } else if response.hovered() {
            ui.painter().rect_filled(rect, radius, colour::HOVER);
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        paint_big(ui, rect, icon, label, ink);
    }
    response
}

fn paint_big(ui: &Ui, rect: Rect, icon: Icon, label: &str, ink: eframe::egui::Color32) {
    let spot = Rect::from_center_size(
        pos2(
            rect.center().x,
            rect.top() + 6.0 + size::RIBBON_BIG_ICON / 2.0,
        ),
        vec2(size::RIBBON_BIG_ICON, size::RIBBON_BIG_ICON),
    );
    icons::icon(ui.painter(), spot, icon, ink);
    let room = Rect::from_min_max(pos2(rect.left(), spot.bottom()), rect.max);
    words(
        ui,
        room,
        Align2::CENTER_CENTER,
        label,
        text::ribbon_label(),
        ink,
    );
}

/// A small row: `icon` and `label`, for a few stacked in a column.
/// Faint while `ui` is disabled.
pub(crate) fn row(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let width = 2.0 * size::RIBBON_ROW_PAD
        + size::RIBBON_ROW_ICON
        + size::GAP
        + width_of(ui, label, text::tab());
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(size::radius::SMALL), colour::HOVER);
            colour::TEXT_EMPHASIS
        } else {
            colour::TEXT_BODY
        };
        let spot = Rect::from_center_size(
            pos2(
                rect.left() + size::RIBBON_ROW_PAD + size::RIBBON_ROW_ICON / 2.0,
                rect.center().y,
            ),
            vec2(size::RIBBON_ROW_ICON, size::RIBBON_ROW_ICON),
        );
        icons::icon(ui.painter(), spot, icon, ink);
        let room = Rect::from_min_max(pos2(spot.right() + size::GAP, rect.top()), rect.max);
        words(ui, room, Align2::LEFT_CENTER, label, text::tab(), ink);
    }
    response
}

/// A flat, compact strip in the ribbon's band, centred `over` a column
/// (Properties'): one row of small buttons at a control's height, with no
/// label under it, and the line on its left as a group's. `add` fills it
/// from the left.
pub(crate) fn flat_strip(
    ui: &mut Ui,
    band: Rect,
    over: eframe::egui::Rangef,
    width: f32,
    add: impl FnOnce(&mut Ui),
) {
    let width = width
        .min(over.span() - 2.0 * size::RIBBON_GROUP_PAD)
        .max(0.0);
    let left = over.center() - width / 2.0;
    let row = Rect::from_center_size(
        pos2(left + width / 2.0, band.center().y),
        vec2(width, size::ICON_BUTTON),
    );
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    inside.spacing_mut().item_spacing = vec2(size::GAP, 0.0);
    add(&mut inside);
    let line = band.shrink2(vec2(0.0, 8.0)).y_range();
    ui.painter()
        .vline(over.min - 0.5, line, Stroke::new(size::LINE, colour::LINE));
}

/// The light button, compact: `icon` and `label` side by side at a
/// control's height, for [`flat_strip`].
pub(crate) fn light_small(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let font = text::row();
    let width =
        2.0 * size::GAP + size::ICON_SMALL + 4.0 + width_of(ui, label, font.clone()) + size::GAP;
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::ICON_BUTTON), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::PLAY_FILL
        };
        let radius = CornerRadius::same(size::radius::CONTROL);
        ui.painter().rect_filled(rect, radius, fill);
        let spot = Rect::from_center_size(
            pos2(
                rect.left() + size::GAP + size::ICON_SMALL / 2.0,
                rect.center().y,
            ),
            vec2(size::ICON_SMALL, size::ICON_SMALL),
        );
        icons::icon(ui.painter(), spot, icon, colour::ON_ACCENT);
        let room = Rect::from_min_max(pos2(spot.right() + 4.0, rect.top()), rect.max);
        words(
            ui,
            room,
            Align2::LEFT_CENTER,
            label,
            font,
            colour::ON_ACCENT,
        );
        super::widgets::focus_ring(ui, rect, &response, radius);
    }
    #[cfg(test)]
    super::test_window::note(&response, label);
    response
}

/// How wide the compact light button is with `label`.
pub(crate) fn light_small_width(ui: &Ui, label: &str) -> f32 {
    2.0 * size::GAP + size::ICON_SMALL + 4.0 + width_of(ui, label, text::row()) + size::GAP
}

/// A compact row of the ribbon with a checkbox: its box and `label`,
/// clickable as one, as Solis's grid group's rows. An empty box keeps an
/// outline that shows.
pub(crate) fn check_row(ui: &mut Ui, label: &str, on: &mut bool) -> Response {
    let font = text::ribbon_label();
    let width = size::RIBBON_CHECK + size::GAP * 1.5 + width_of(ui, label, font.clone());
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    let checked = *on;
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, checked, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let mark = Rect::from_min_size(
            pos2(rect.left(), rect.center().y - size::RIBBON_CHECK / 2.0),
            vec2(size::RIBBON_CHECK, size::RIBBON_CHECK),
        );
        let radius = CornerRadius::same(size::radius::SMALL - 1);
        if checked {
            painter.rect_filled(mark, radius, colour::ACCENT);
            icons::icon(painter, mark.shrink(1.0), Icon::Check, colour::ON_ACCENT);
        } else {
            let edge = if response.hovered() {
                colour::TEXT_BODY
            } else {
                colour::TEXT_META
            };
            painter.rect_stroke(
                mark,
                radius,
                Stroke::new(size::LINE, edge),
                eframe::egui::StrokeKind::Inside,
            );
        }
        super::widgets::focus_ring(ui, mark.expand(2.0), &response, radius);
        let ink = if !enabled {
            colour::TEXT_FAINT
        } else if response.hovered() {
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_BODY
        };
        painter.text(
            pos2(mark.right() + size::GAP * 1.5, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            ink,
        );
    }
    response
}

/// A compact row of the ribbon with words, `name · value`, clickable: as
/// Solis's "Grid · 16 px".
pub(crate) fn words_row(ui: &mut Ui, name: &str, value: &str) -> Response {
    let font = text::ribbon_label();
    let words_shown = format!("{name} · {value}");
    let width = width_of(ui, &words_shown, font.clone());
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::RIBBON_ROW_H), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &words_shown));
    if ui.is_rect_visible(rect) {
        let ink = if response.hovered() {
            colour::TEXT_PRIMARY
        } else {
            colour::TEXT_BODY
        };
        ui.painter().text(
            pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            words_shown,
            font,
            ink,
        );
    }
    response
}

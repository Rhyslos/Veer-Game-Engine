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
/// `label` goes underneath, with a line after it.
pub(crate) fn group(ribbon: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let band = ribbon.max_rect();
    let left = ribbon.cursor().min.x;
    let label_top = band.bottom() - size::RIBBON_LABEL_H - size::RIBBON_TOP_PAD;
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

/// The Play group's button: the one light button on screen, `icon` over
/// `label` in dark ink.
pub(crate) fn light(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let width = light_width(ui, label);
    let (rect, response) = ui.allocate_exact_size(vec2(width, size::RIBBON_BIG[1]), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            colour::TEXT_EMPHASIS
        } else {
            colour::PLAY_FILL
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(size::radius::TAB), fill);
        paint_big(ui, rect, icon, label, colour::ON_ACCENT);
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

/// A strip of the ribbon over `over`, a column under it (the play strip,
/// over Properties): `width` points of buttons (as `add` puts them in),
/// centred over the column, its `label` underneath, and a line where the
/// column starts.
pub(crate) fn strip(
    ui: &mut Ui,
    band: Rect,
    over: eframe::egui::Rangef,
    label: &str,
    width: f32,
    add: impl FnOnce(&mut Ui),
) {
    let centre = over.center();
    let width = width
        .min(over.span() - 2.0 * size::RIBBON_GROUP_PAD)
        .max(0.0);
    let left = centre - width / 2.0;
    let right = centre + width / 2.0;
    let label_top = band.bottom() - size::RIBBON_LABEL_H - size::RIBBON_TOP_PAD;
    let body = Rect::from_min_max(
        pos2(left, band.top() + size::RIBBON_TOP_PAD),
        pos2(right, label_top),
    );
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(body)
            .layout(Layout::left_to_right(Align::Min)),
    );
    inside.spacing_mut().item_spacing = vec2(size::RIBBON_GAP, 0.0);
    add(&mut inside);
    let label_room =
        Rect::from_x_y_ranges(left..=right, label_top..=(label_top + size::RIBBON_LABEL_H));
    words(
        ui,
        label_room,
        Align2::CENTER_CENTER,
        label,
        text::ribbon_label(),
        colour::TEXT_META,
    );
    let line = band.shrink2(vec2(0.0, 8.0)).y_range();
    ui.painter()
        .vline(over.min - 0.5, line, Stroke::new(size::LINE, colour::LINE));
}

/// How wide the light button is with `label`, for [`strip`].
pub(crate) fn light_width(ui: &Ui, label: &str) -> f32 {
    let [least_w, _] = size::RIBBON_BIG;
    least_w.max(width_of(ui, label, text::ribbon_label()) + 2.0 * size::RIBBON_BIG_PAD) + 8.0
}

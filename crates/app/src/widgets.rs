//! The interface's shared parts. Every window uses these, never its own
//! version, so each kind of element looks and behaves the same everywhere.

use crate::theme;
use eframe::egui::{
    self, Align2, CornerRadius, Frame, Margin, Response, Sense, Stroke, StrokeKind, Ui, vec2,
};

/// What a button looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A grey fill with a border: for most actions.
    Plain,
    /// The accent's fill: for the one main step of a page.
    Primary,
}

/// A button for an ordinary action.
pub(crate) fn plain(ui: &mut Ui, label: &str) -> Response {
    button(ui, label, Kind::Plain)
}

/// The button for a page's one main step.
pub(crate) fn primary(ui: &mut Ui, label: &str) -> Response {
    button(ui, label, Kind::Primary)
}

fn button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    let font = theme::semibold(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), theme::TEXT_STRONG);
    let size = vec2(
        galley.size().x + 2.0 * theme::BUTTON_PAD,
        theme::BUTTON_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let hovered = response.hovered();
    let (fill, ink) = match kind {
        Kind::Plain if hovered => (theme::BUTTON_HOVER, theme::TEXT_STRONG),
        Kind::Plain => (theme::BUTTON, theme::TEXT_STRONG),
        Kind::Primary if hovered => (theme::ACCENT.gamma_multiply(1.12), theme::ON_ACCENT),
        Kind::Primary => (theme::ACCENT, theme::ON_ACCENT),
    };
    let radius = CornerRadius::same(theme::BUTTON_RADIUS);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    if kind == Kind::Plain {
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, theme::BUTTON_BORDER),
            StrokeKind::Inside,
        );
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, ink);
    response
}

/// A card: a raised, bordered box holding `add`.
pub(crate) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, theme::CARD_BORDER))
        .corner_radius(CornerRadius::same(theme::CARD_RADIUS))
        .inner_margin(Margin::same(theme::CARD_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A page's heading, with a quiet sentence under it.
pub(crate) fn page_head(ui: &mut Ui, title: &str, sentence: &str) {
    ui.label(
        egui::RichText::new(title)
            .font(theme::semibold(26.0))
            .color(theme::TEXT_STRONG),
    );
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(sentence)
            .font(theme::regular(15.0))
            .color(theme::TEXT_WEAK),
    );
}

/// Words in `colour`, at `size` points.
pub(crate) fn words(ui: &mut Ui, text: &str, size: f32, colour: egui::Color32) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::regular(size))
            .color(colour),
    );
}

/// Strong words, at `size` points.
pub(crate) fn strong(ui: &mut Ui, text: &str, size: f32) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::semibold(size))
            .color(theme::TEXT_STRONG),
    );
}

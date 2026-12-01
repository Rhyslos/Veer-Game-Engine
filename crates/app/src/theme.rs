//! The look: the project lead's dark design's colours, sizes and fonts.
//! Every part of the interface takes its colours and sizes from here, so
//! the whole program changes together.

use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::Arc;

const fn grey(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// Behind everything.
pub(crate) const APP: Color32 = grey(0x0e);
/// The side panel.
pub(crate) const PANEL: Color32 = grey(0x14);
/// A card.
pub(crate) const CARD: Color32 = grey(0x1f);
/// A card's border; lines between parts.
pub(crate) const CARD_BORDER: Color32 = grey(0x2a);
/// A plain button's fill.
pub(crate) const BUTTON: Color32 = grey(0x26);
/// A plain button's fill under the pointer.
pub(crate) const BUTTON_HOVER: Color32 = grey(0x2e);
/// A plain button's border.
pub(crate) const BUTTON_BORDER: Color32 = grey(0x33);
/// Headings and names.
pub(crate) const TEXT_STRONG: Color32 = grey(0xe6);
/// Ordinary words.
pub(crate) const TEXT: Color32 = grey(0xc8);
/// Quiet words: explanations, paths.
pub(crate) const TEXT_WEAK: Color32 = grey(0x8c);
/// The accent: the main button, a selected row's mark.
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x5c, 0x9c, 0xff);
/// Words on the accent.
pub(crate) const ON_ACCENT: Color32 = grey(0x0e);
/// Something went well, as words.
pub(crate) const SUCCESS: Color32 = Color32::from_rgb(0x8f, 0xd4, 0xa8);
/// Something went wrong, as words.
pub(crate) const ERROR: Color32 = Color32::from_rgb(0xf0, 0x8a, 0x84);

/// Rounding of buttons.
pub(crate) const BUTTON_RADIUS: u8 = 6;
/// Rounding of cards.
pub(crate) const CARD_RADIUS: u8 = 8;
/// A button's height.
pub(crate) const BUTTON_HEIGHT: f32 = 32.0;
/// Room each side of a button's word.
pub(crate) const BUTTON_PAD: f32 = 14.0;
/// Room inside a card.
pub(crate) const CARD_PAD: f32 = 18.0;
/// Room round a page.
pub(crate) const PAGE_PAD: f32 = 40.0;

const REGULAR: &str = "Inter";
const SEMIBOLD: &str = "Inter SemiBold";

/// Ordinary words, at `size` points.
pub(crate) fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Headings and buttons' words, at `size` points.
pub(crate) fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

/// The interface font, in front of egui's own (kept for symbols).
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        REGULAR.into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        SEMIBOLD.into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, REGULAR.into());
    let rest: Vec<String> = proportional.iter().skip(1).cloned().collect();
    let mut semibold = vec![SEMIBOLD.to_string()];
    semibold.extend(rest);
    fonts
        .families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    fonts
}

/// Gives the window the look: fonts, colours and sizes.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    let mut visuals = Visuals::dark();
    visuals.panel_fill = APP;
    visuals.window_fill = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, CARD_BORDER);
    ctx.set_visuals(visuals);
}

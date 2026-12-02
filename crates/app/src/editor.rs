//! The editor: the tab bar along the top, as the earlier engine's (File,
//! whose menu holds what's done with the project and the program, then
//! the tabs), and the viewport under it: the world
//! drawn by the `render` crate into a picture the window shows, with a
//! crowd of test sprites, the lower ones standing in front.

use crate::ui::theme::{colour, size};
use crate::ui::widgets;
use eframe::{egui, egui_wgpu, wgpu};
use render::{Camera, PictureId, Renderer, Sprite, Target};

/// The test sprite: a 16 by 16 pixel character.
const TEST_SPRITE: &[u8] = include_bytes!("../assets/test-sprite.png");

/// The viewport's background, behind everything drawn: the theme's
/// viewport grey.
const BACKGROUND: [f32; 4] = [
    colour::VIEWPORT.r() as f32 / 255.0,
    colour::VIEWPORT.g() as f32 / 255.0,
    colour::VIEWPORT.b() as f32 / 255.0,
    1.0,
];

/// What the editor asks the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// Nothing.
    Nothing,
    /// Go back to the launcher.
    Launcher,
}

/// The editor's viewport: what it draws, and the picture the window shows.
pub(crate) struct Editor {
    renderer: Renderer,
    sprites: Vec<Sprite>,
    camera: Camera,
    shown: Option<Shown>,
}

/// The picture the viewport draws into, as the window knows it.
struct Shown {
    target: Target,
    texture: egui::TextureId,
}

impl Editor {
    /// Opens the editor on the window's GPU, or explains why it can't.
    pub(crate) fn new(gpu: &egui_wgpu::RenderState) -> Result<Self, String> {
        let mut renderer = Renderer::new(&gpu.device);
        let picture = load_picture(&mut renderer, gpu, TEST_SPRITE)?;
        Ok(Self {
            renderer,
            sprites: crowd(picture),
            camera: Camera {
                centre: [0.0, 0.0],
                pixels_per_unit: 16.0,
                zoom: 3.0,
            },
            shown: None,
        })
    }

    /// Draws the editor; what the person asked the window to do.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Asked {
        let mut asked = Asked::Nothing;
        egui::Panel::top("tab bar")
            .frame(
                egui::Frame::new()
                    .fill(colour::APP)
                    .inner_margin(egui::Margin::symmetric(size::TAB_BAR_PAD as i8, 0)),
            )
            .exact_size(size::TAB_BAR_H)
            .show_separator_line(false)
            .show(ui, |ui| {
                let bar = ui.max_rect();
                let room = egui::Rect::from_min_max(
                    egui::pos2(bar.left(), bar.bottom() - size::TAB_H),
                    bar.right_bottom(),
                );
                let mut strip = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(room)
                        .layout(egui::Layout::left_to_right(egui::Align::Max)),
                );
                strip.spacing_mut().item_spacing.x = 0.0;
                let file = widgets::tab(&mut strip, "File", false);
                file_menu(&file, &mut asked);
                widgets::tab(&mut strip, "Home", true);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colour::VIEWPORT))
            .show(ui, |ui| self.viewport(ui, gpu));
        asked
    }

    /// Draws the world into the viewport's picture, sized to the space it
    /// has in real pixels, and shows it.
    fn viewport(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) {
        let room = ui.available_size();
        let scale = ui.ctx().pixels_per_point();
        let size = [
            (room.x * scale).round().max(1.0) as u32,
            (room.y * scale).round().max(1.0) as u32,
        ];
        self.prepare(gpu, size);
        let Some(shown) = &self.shown else {
            return;
        };
        self.renderer.draw(
            &gpu.device,
            &gpu.queue,
            &shown.target,
            &self.camera,
            &self.sprites,
            BACKGROUND,
        );
        let texture = shown.texture;
        ui.add(egui::Image::new((texture, room)));
    }

    /// The viewport's picture, made again when its size changes.
    fn prepare(&mut self, gpu: &egui_wgpu::RenderState, size: [u32; 2]) {
        let stale = self
            .shown
            .as_ref()
            .is_none_or(|shown| shown.target.size() != size);
        if stale {
            let target = Target::new(&gpu.device, size);
            let mut egui_renderer = gpu.renderer.write();
            let texture = match &self.shown {
                Some(old) => {
                    egui_renderer.update_egui_texture_from_wgpu_texture(
                        &gpu.device,
                        target.view(),
                        wgpu::FilterMode::Nearest,
                        old.texture,
                    );
                    old.texture
                }
                None => egui_renderer.register_native_texture(
                    &gpu.device,
                    target.view(),
                    wgpu::FilterMode::Nearest,
                ),
            };
            self.shown = Some(Shown { target, texture });
        }
    }
}

/// The File menu, opened by its tab: opening and saving (greyed out until
/// projects and levels exist), going back to the launcher, and quitting.
fn file_menu(tab: &egui::Response, asked: &mut Asked) {
    egui::Popup::menu(tab).show(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_width(size::FILE_MENU_W);
        ui.add_enabled_ui(false, |ui| {
            widgets::menu_row(ui, "Open…", "Ctrl + O")
                .on_disabled_hover_text("Comes with projects");
            widgets::menu_row(ui, "Save", "Ctrl + S").on_disabled_hover_text("Comes with levels");
        });
        widgets::menu_line(ui);
        if widgets::menu_row(ui, "Back to the launcher", "").clicked() {
            *asked = Asked::Launcher;
            ui.close();
        }
        if widgets::menu_row(ui, "Quit Veer", "").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}

/// How many slimes stand in the test crowd.
const CROWD: u32 = 150;

/// A crowd of slimes scattered over the viewport, some facing left, some a
/// shade darker, all overlapping, so the ones lower down stand in front.
/// The same crowd every time: each slime's place comes from its number.
fn crowd(picture: PictureId) -> Vec<Sprite> {
    (0..CROWD)
        .map(|n| {
            let a = scatter(n, 1);
            let b = scatter(n, 2);
            let shade = 0.75 + 0.25 * scatter(n, 3);
            Sprite {
                flip_x: n % 3 == 0,
                tint: [shade, shade, shade, 1.0],
                ..Sprite::new(picture, [(a - 0.5) * 20.0, (b - 0.5) * 11.0])
            }
        })
        .collect()
}

/// A number from 0 to 1 that looks random but is always the same for the
/// same `n` and `salt`.
fn scatter(n: u32, salt: u32) -> f32 {
    let mut x = n
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// Reads a PNG and uploads it.
fn load_picture(
    renderer: &mut Renderer,
    gpu: &egui_wgpu::RenderState,
    png: &[u8],
) -> Result<PictureId, String> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| format!("couldn't read the picture: {e}"))?
        .to_rgba8();
    let size = [picture.width(), picture.height()];
    renderer
        .add_picture(&gpu.device, &gpu.queue, size, picture.as_raw())
        .ok_or_else(|| "the picture couldn't be uploaded".to_string())
}

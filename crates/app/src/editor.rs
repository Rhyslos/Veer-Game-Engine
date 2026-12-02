//! The editor. For now, only its viewport: the world drawn by the
//! `render` crate into a picture the window shows, with a test sprite
//! standing in the middle.

use crate::{theme, widgets};
use eframe::{egui, egui_wgpu, wgpu};
use render::{Camera, PictureId, Renderer, Sprite, Target};

/// The test sprite: a 16 by 16 pixel character.
const TEST_SPRITE: &[u8] = include_bytes!("../assets/test-sprite.png");

/// The viewport's background, behind everything drawn.
const BACKGROUND: [f32; 4] = [0.11, 0.11, 0.11, 1.0];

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
            sprites: vec![Sprite::new(picture, [0.0, -0.5])],
            camera: Camera {
                centre: [0.0, 0.0],
                pixels_per_unit: 16.0,
                zoom: 6.0,
            },
            shown: None,
        })
    }

    /// Draws the editor; what the person asked the window to do.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, gpu: &egui_wgpu::RenderState) -> Asked {
        let mut asked = Asked::Nothing;
        egui::Panel::top("editor bar")
            .frame(
                egui::Frame::new()
                    .fill(theme::PANEL)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if widgets::plain(ui, "Back to the launcher").clicked() {
                        asked = Asked::Launcher;
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::APP))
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

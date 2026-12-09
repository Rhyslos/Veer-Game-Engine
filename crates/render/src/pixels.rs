//! The game's pixels: how many make a world unit, the size of the picture
//! the game is drawn at (its resolution), and how that picture is scaled
//! to fill the window.
//!
//! The game is always drawn at its own resolution into a small picture,
//! then that picture is scaled up. So a pixel-art game stays exactly as
//! drawn at any window size, and a game looks the same on every screen.

/// How the game's picture is scaled to fill the space it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// By whole numbers only (2×, 3×…), the largest that fits, with bars
    /// round it: every game pixel is the same number of screen pixels, so
    /// pixel art stays crisp.
    PixelPerfect,
    /// As large as fits, keeping its shape, with bars only where the
    /// shapes differ: fills more of the space, smoothed.
    Smooth,
}

/// The game's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelSettings {
    /// Game pixels per world unit: a 16-pixel sprite is one unit tall at
    /// 16.
    pub per_unit: f32,
    /// The size of the picture the game is drawn at, in game pixels.
    pub resolution: [u32; 2],
    /// How that picture fills the space it has.
    pub scaling: Scaling,
    /// Whether pictures are blended between their pixels when drawn
    /// bigger: for high-resolution art. Pixel art stays sharp without.
    pub smooth_pictures: bool,
}

impl Default for PixelSettings {
    fn default() -> Self {
        Self {
            per_unit: 16.0,
            resolution: [320, 180],
            scaling: Scaling::PixelPerfect,
            smooth_pictures: false,
        }
    }
}

/// Where the game's picture goes in a space `room` screen pixels: its
/// size, and its corner's distance from the space's top-left, in screen
/// pixels, centred.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// The picture's size on screen, in screen pixels.
    pub size: [f32; 2],
    /// Its top-left corner, from the space's top-left, in screen pixels.
    pub offset: [f32; 2],
    /// How many screen pixels a game pixel takes, each way.
    pub scale: f32,
}

impl PixelSettings {
    /// Where the game's picture goes in a space `room` screen pixels.
    /// Pixel-perfect takes the largest whole scale that fits; in a space
    /// too small for 1×, it shrinks to fit, so the whole picture always
    /// shows (the project lead's choice: shrunk, it can't stay sharp).
    pub fn fit(&self, room: [f32; 2]) -> Fit {
        let [w, h] = [
            self.resolution[0].max(1) as f32,
            self.resolution[1].max(1) as f32,
        ];
        let largest = (room[0] / w).min(room[1] / h).max(0.0);
        let scale = match self.scaling {
            Scaling::PixelPerfect if largest >= 1.0 => largest.floor(),
            Scaling::PixelPerfect | Scaling::Smooth => largest,
        };
        let size = [w * scale, h * scale];
        Fit {
            size,
            offset: [
                ((room[0] - size[0]) / 2.0).round(),
                ((room[1] - size[1]) / 2.0).round(),
            ],
            scale,
        }
    }
}

//! Parallax layers: a sprite that moves with the game's camera at its own
//! speed, so far hills drift slowly and leaves in front rush past.
//!
//! A layer is exactly where it was put while the game's camera is where
//! it started; as the camera moves, the layer moves its scroll's share of
//! that, each way ([`Parallax::shift`]): 0 stays put on the screen, 1
//! moves with the world, above 1 faster. Layers are drawn behind
//! everything (the slowest furthest back), or in front of it all.

/// An entity's parallax layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parallax {
    /// How far it moves with the camera, across and up: 0 stays still on
    /// the screen, 1 moves with the world, 2 twice as far.
    pub scroll: [f32; 2],
    /// Drawn again and again side by side across, and above and below.
    pub repeat: [bool; 2],
    /// Drawn over everything instead of behind it.
    pub in_front: bool,
}

impl Default for Parallax {
    fn default() -> Self {
        Self {
            scroll: [0.5, 0.5],
            repeat: [true, false],
            in_front: false,
        }
    }
}

/// The most a layer may scroll, each way.
pub const MOST_SCROLL: f32 = 4.0;

impl Parallax {
    /// How far the layer is moved from where it stands, for a camera that
    /// has moved `camera` since it started: what it doesn't move with it.
    pub fn shift(&self, camera: [f32; 2]) -> [f32; 2] {
        [
            camera[0] * (1.0 - self.scroll[0]),
            camera[1] * (1.0 - self.scroll[1]),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_moves_its_scroll_s_share_of_the_camera() {
        let far = Parallax {
            scroll: [0.25, 1.0],
            ..Parallax::default()
        };
        // The camera moved 8 across, 2 up: a quarter-speed layer is moved
        // 6 along with it (so it shows having moved 2), and one moving
        // with the world isn't moved at all.
        assert_eq!(far.shift([8.0, 2.0]), [6.0, 0.0]);
        let sky = Parallax {
            scroll: [0.0, 0.0],
            ..Parallax::default()
        };
        assert_eq!(sky.shift([8.0, 2.0]), [8.0, 2.0]);
    }
}

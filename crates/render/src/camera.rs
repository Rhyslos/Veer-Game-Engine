//! The camera: which part of the world a picture shows.
//!
//! The world is measured in units, y up. A picture shows `pixels_per_unit`
//! pixels for every unit at zoom 1, centred on `centre`. Zoom goes in
//! steps ([`ZOOMS`]): whole numbers from 1 up, so every game pixel stays
//! the same size, and halves and quarters below, to see more at once.

/// The zoom's steps, smallest first.
pub const ZOOMS: [f32; 8] = [0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0];

/// Where the camera looks, and how close.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The point in the world at the picture's middle, in units.
    pub centre: [f32; 2],
    /// Screen pixels per world unit, at zoom 1.
    pub pixels_per_unit: f32,
    /// How close: 2 shows everything twice as big.
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            centre: [0.0, 0.0],
            pixels_per_unit: 16.0,
            zoom: 1.0,
        }
    }
}

impl Camera {
    /// The numbers the shader turns a world point into the picture's
    /// -1 to 1 space with, for a picture `size` pixels: a scale, then an
    /// offset, each for x and y.
    pub fn to_clip(&self, size: [u32; 2]) -> [f32; 4] {
        let pixels = self.pixels_per_unit * self.zoom;
        let sx = 2.0 * pixels / size[0].max(1) as f32;
        let sy = 2.0 * pixels / size[1].max(1) as f32;
        [sx, sy, -self.centre[0] * sx, -self.centre[1] * sy]
    }

    /// The world point at `pixel` (from a picture's top-left corner) in a
    /// picture `size` pixels: `to_pixel` turned round.
    pub fn to_world(&self, pixel: [f32; 2], size: [u32; 2]) -> [f32; 2] {
        let pixels = (self.pixels_per_unit * self.zoom).max(f32::EPSILON);
        [
            (pixel[0] - size[0] as f32 / 2.0) / pixels + self.centre[0],
            (size[1] as f32 / 2.0 - pixel[1]) / pixels + self.centre[1],
        ]
    }

    /// Moves the camera so the world slides by `by` picture pixels (right
    /// and down), as a hand dragging it would.
    pub fn drag(&mut self, by: [f32; 2]) {
        let pixels = (self.pixels_per_unit * self.zoom).max(f32::EPSILON);
        self.centre[0] -= by[0] / pixels;
        self.centre[1] += by[1] / pixels;
    }

    /// Zooms `steps` steps in (out when negative), keeping the world point
    /// under `pixel` where it is, in a picture `size` pixels.
    pub fn zoom_at(&mut self, steps: i32, pixel: [f32; 2], size: [u32; 2]) {
        let before = self.to_world(pixel, size);
        let now = ZOOMS
            .iter()
            .position(|z| *z >= self.zoom)
            .unwrap_or(ZOOMS.len() - 1) as i32;
        let next = (now + steps).clamp(0, ZOOMS.len() as i32 - 1) as usize;
        self.zoom = ZOOMS[next];
        let after = self.to_world(pixel, size);
        self.centre[0] += before[0] - after[0];
        self.centre[1] += before[1] - after[1];
    }

    /// This camera with its centre on a whole picture pixel, so pixel art
    /// never shimmers as it moves.
    pub fn snapped(&self) -> Self {
        let pixels = (self.pixels_per_unit * self.zoom).max(f32::EPSILON);
        Self {
            centre: self.centre.map(|c| (c * pixels).round() / pixels),
            ..*self
        }
    }

    /// Where the world point `world` lands in a picture `size` pixels, in
    /// pixels from its top-left corner.
    pub fn to_pixel(&self, world: [f32; 2], size: [u32; 2]) -> [f32; 2] {
        let pixels = self.pixels_per_unit * self.zoom;
        [
            (world[0] - self.centre[0]) * pixels + size[0] as f32 / 2.0,
            size[1] as f32 / 2.0 - (world[1] - self.centre[1]) * pixels,
        ]
    }
}

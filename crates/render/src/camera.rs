//! The camera: which part of the world a picture shows.
//!
//! The world is measured in units, y up. A picture shows `pixels_per_unit`
//! screen pixels for every unit at zoom 1, centred on `centre`.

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

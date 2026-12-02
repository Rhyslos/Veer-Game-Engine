# render/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The renderer (`Renderer`): uploads pictures (`add_picture`) and draws sprites into a `Target`. A `Sprite` is one picture placed in the world, standing on its feet (its bottom middle). Sprites are drawn by layer, then depth, then feet (within a layer, the lower on screen is in front, so things walk behind each other); neighbours sharing a picture are drawn in one go. |
| `camera.rs` | The camera (`Camera`): which part of the world a picture shows. The world is measured in units, y up; a picture shows `pixels_per_unit` pixels a unit at zoom 1. |
| `sprite.wgsl` | The GPU's drawing program for sprites: each one a quad, its picture sampled sharp (nearest pixel), written exactly as stored. |
| `tests.rs` | Tests: the camera's arithmetic, the drawing order, and two that draw on the GPU and check the pixels (where a sprite lands; where two overlap, which is in front) (it passes, saying so, on a machine with no GPU). |

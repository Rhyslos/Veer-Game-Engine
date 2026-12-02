# render/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The renderer (`Renderer`): uploads pictures (`add_picture`) and draws sprites into a `Target`. A `Sprite` is one picture placed in the world, standing on its feet (its bottom middle), drawn by layer, then depth. |
| `camera.rs` | The camera (`Camera`): which part of the world a picture shows. The world is measured in units, y up; a picture shows `pixels_per_unit` pixels a unit at zoom 1. |
| `sprite.wgsl` | The GPU's drawing program for sprites: each one a quad, its picture sampled sharp (nearest pixel), written exactly as stored. |
| `tests.rs` | Tests: the camera's arithmetic, the drawing order, and one that draws a sprite on the GPU and checks its pixels (it passes, saying so, on a machine with no GPU). |

# render/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The renderer (`Renderer`): uploads pictures (`add_picture`, numbered in the order they're added) and draws sprites into a `Target`. A `Sprite` is one picture placed in the world, standing on its feet (its bottom middle), perhaps mirrored, grown or turned about its feet. Sprites are drawn by layer, then depth, then feet (within a layer, the lower on screen is in front, so things walk behind each other); neighbours sharing a picture are drawn in one go. |
| `camera.rs` | The camera (`Camera`): which part of the world a picture shows. The world is measured in units, y up; a picture shows `pixels_per_unit` pixels a unit at zoom 1. It turns world points into picture pixels and back, moves as a hand drags (`drag`), zooms in steps towards a point (`zoom_at`, steps in `ZOOMS`: whole numbers from 1 up, halves and quarters below), and sits on a whole pixel (`snapped`) so pixel art never shimmers as it moves. |
| `pixels.rs` | The game's pixels (`PixelSettings`): game pixels per world unit, the resolution the game is drawn at, and how that picture fills the window (`Scaling`: pixel-perfect, by whole numbers with bars round it, or smooth). `fit` works out the picture's size and place. |
| `sprite.wgsl` | The GPU's drawing program for sprites: each one a quad, turned about its feet, its picture sampled sharp (nearest pixel), written exactly as stored. |
| `tests.rs` | Tests: the camera's and the scaling's arithmetic, the drawing order, and two that draw on the GPU and check the pixels (where a sprite lands; where a turned one lands; where two overlap, which is in front) (it passes, saying so, on a machine with no GPU). |

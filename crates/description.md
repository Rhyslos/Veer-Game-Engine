# crates

Veer's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`veer-game-engine.exe`): the launcher, which keeps it up to date, and the editor it starts in a window of its own. |
| `game/` | The running game, apart from the editor: its clock (fixed ticks, 60 a second unless the game's settings say otherwise, the same on every computer), its input as named actions, its entities, with parents and children, found by where they are through a grid, levels saved as text, undo and redo, sprites' clips, tile maps and colliders (on 16 layers), moving against them, data tables, components written in code, seeded random numbers, and the bridge game code calls the engine through. |
| `render/` | Draws the 2D world: sprites, seen through a camera, into an off-screen picture the window shows. |
| `updater/` | Finding, downloading and checking new builds of Veer on GitHub, and starting their installer. Used only by `app`. |

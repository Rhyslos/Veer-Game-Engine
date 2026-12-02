# crates

Veer's code, one crate for each job.

| Crate | What it does |
| --- | --- |
| `app/` | The program itself (`veer.exe`): the launcher, which keeps Veer up to date, and the editor it opens. |
| `game/` | The running game, apart from the editor: its clock (fixed ticks, 60 a second, the same on every computer), its input as named actions, its entities, with parents and children, levels saved as text, undo and redo, sprites' clips and tile maps. |
| `render/` | Draws the 2D world: sprites, seen through a camera, into an off-screen picture the window shows. |
| `updater/` | Finding, downloading and checking new builds of Veer on GitHub, and starting their installer. Used only by `app`. |

# game

The running game (its clock, its input as named actions, its entities, their colliders and the grid of what's where, moving against colliders, levels saved as text, undo and redo, data tables, seeded random numbers, and the bridge game code calls the engine through), apart from the editor and from drawing: games ship without the editor, and the renderer only draws what it's handed.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings, and the libraries it uses: serde and toml, to read and write levels, mlua, which runs game code on Luau, and Veer's translator (from its own repository, without its runner), which turns `.vr` files into Luau. |
| `src/` | The code: see its `description.md`. |

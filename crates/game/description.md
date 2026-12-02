# game

The running game (its clock, its input as named actions, its entities, levels saved as text, and undo and redo), apart from the editor and from drawing: games ship without the editor, and the renderer only draws what it's handed.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings, and the libraries it uses: serde and toml, to read and write levels. |
| `src/` | The code: see its `description.md`. |

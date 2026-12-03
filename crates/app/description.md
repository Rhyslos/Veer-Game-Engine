# app

The Veer Game Engine program, `veer-game-engine.exe`. It opens the launcher, which keeps it up to date, makes and opens projects, and opens the editor on them; the editor is laid out as the project lead's design: a tab bar, a ribbon, the Level and Properties slots either side of the viewport, the bottom panel under it, and a status bar.

| File or folder | What it's for |
| --- | --- |
| `Cargo.toml` | The crate's settings; its program is named `veer-game-engine`. Among its libraries, `jiff` reads the computer's clock in its own time zone, for the Console's times. |
| `build.rs` | Builds the logo into the Windows program file. |
| `src/` | The code: see its `description.md`. |
| `assets/` | Files built into the program: see its `description.md`. |

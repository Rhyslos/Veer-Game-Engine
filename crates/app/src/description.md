# app/src

| File | What it's for |
| --- | --- |
| `main.rs` | Starts the window with the launcher and the logo, and installs a downloaded update once the window has closed. |
| `branding.rs` | The program's name and everything spelled from it (its file, its installer, where its builds are published), and the logo's picture. The only place the name is written: the build workflow reads it from here too. |
| `ui/` | The interface's look and shared parts: the theme, the icons and the widgets. See its `description.md`. |
| `launcher.rs` | The launcher window, laid out as the design's File page: the column down the left (the logo, the name and build, Back to the editor once it's been opened, Projects and Updates) and the page in front. Projects opens the editor; Updates offers newer builds. The editor opens in the same window. |
| `editor/` | The editor: its frame laid out as the design (tab bar, ribbon, slots, status bar) and its viewport. See its `description.md`. |
| `scene.rs` | The test scene the editor opens on until projects exist: a crowd of slimes hopping on the game's clock, and the player (the entity named Player), a lime slime that walks with Move, jumps with Jump and leans into its walk, carrying a little one on its head as its child. `sprites` turns a level's entities into the sprites that show them, each with its entity, sorted by where the top of its family stands. |
| `scene_tests.rs` | The scene's tests: the slimes' hops, the player walking, jumping, leaning and saving where it stands, and the sprites made from a level. |
| `level_file.rs` | Level files on disk (`.vge`, for Veer Game Engine: the Veer language's own files are `.vr`): reading one (refusing it, saying why, if it's too big, not text or damaged), saving one (written beside it, then swapped in, so a save cut short never leaves half a level), and the system's Open and Save windows, on a thread of their own. |
| `level_file_tests.rs` | Tests of `level_file.rs`: saving and opening again, saving over, refused files, and the extension. |
| `gamepad.rs` | Reads the first connected gamepad each frame, on Windows only: its buttons by the names inputs use, and its sticks. Elsewhere there's none. |
| `updates.rs` | The launcher's side of updating: a quiet check as it opens, Update now, Skip this version (remembered), Restart to update, and the installer started once the window closes. |
| `updates_tests.rs` | Tests of `updates.rs`: what's offered, what's skipped and remembered, and what installs on closing. |

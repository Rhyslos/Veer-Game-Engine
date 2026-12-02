# app/src

| File | What it's for |
| --- | --- |
| `main.rs` | Starts the window with the launcher and the logo, and installs a downloaded update once the window has closed. |
| `branding.rs` | The program's name and everything spelled from it (its file, its installer, where its builds are published), and the logo's picture. The only place the name is written: the build workflow reads it from here too. |
| `ui/` | The interface's look and shared parts: the theme, the icons and the widgets. See its `description.md`. |
| `launcher.rs` | The launcher window, laid out as the design's File page: the column down the left (the logo, the name and build, Back to the editor once it's been opened, Projects and Updates) and the page in front. Projects opens the editor; Updates offers newer builds. The editor opens in the same window. |
| `editor.rs` | The editor: the tab bar (File, whose menu has Open and Save, greyed out until projects and levels exist, Back to the launcher and Quit Veer; then Home) and the viewport under it: the game drawn at its own resolution (320 by 180) by the `render` crate, then scaled pixel-perfect or smooth (the switch in the corner, with the zoom beside it). Dragging with the middle or right button moves the camera, and the wheel zooms towards the pointer. A crowd of 150 test sprites, the lower ones standing in front, hopping on the game's clock, and a lime one that walks with the game's Move action and jumps with Jump while it plays, leaning into its walk; it's an entity, carrying a little one on its head as its child, which moves, leans and turns round with it (the keys, mouse buttons and gamepad are handed to the game only then, and let go when the window loses focus); the Playing / Paused switch and the game's time sit in the top-left corner. |
| `editor_tests.rs` | Tests of the editor's sums: the game time as words, the test slimes' hops, and the lime slime walking, jumping and leaning. |
| `gamepad.rs` | Reads the first connected gamepad each frame, on Windows only: its buttons by the names inputs use, and its sticks. Elsewhere there's none. |
| `updates.rs` | The launcher's side of updating: a quiet check as it opens, Update now, Skip this version (remembered), Restart to update, and the installer started once the window closes. |
| `updates_tests.rs` | Tests of `updates.rs`: what's offered, what's skipped and remembered, and what installs on closing. |

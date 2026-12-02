# app/src

| File | What it's for |
| --- | --- |
| `main.rs` | Starts the window with the launcher and the logo, and installs a downloaded update once the window has closed. |
| `branding.rs` | The program's name and everything spelled from it (its file, its installer, where its builds are published), and the logo's picture. The only place the name is written: the build workflow reads it from here too. |
| `theme.rs` | The look: colours, sizes and fonts, from the project lead's dark design. Every part of the interface takes them from here. |
| `widgets.rs` | The shared parts of the interface: the plain and primary buttons, the card, a page's heading, words. Every window uses these, never its own version. |
| `launcher.rs` | The launcher window: the side panel with Open the editor, and the Updates page (a newer build's offer, this copy, the newest build, Check now). The editor opens in the same window. |
| `editor.rs` | The editor. For now only its viewport: the world drawn by the `render` crate into a picture the window shows, with the test sprite in the middle, and Back to the launcher. |
| `updates.rs` | The launcher's side of updating: a quiet check as it opens, Update now, Skip this version (remembered), Restart to update, and the installer started once the window closes. |
| `updates_tests.rs` | Tests of `updates.rs`: what's offered, what's skipped and remembered, and what installs on closing. |

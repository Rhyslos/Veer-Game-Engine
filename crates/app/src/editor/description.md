# app/src/editor

The editor, laid out as the project lead's design (the earlier engine's G layout): the tab bar, the ribbon, the frame of slots, and the status bar. Its parts come from the shared `ui/` folder; this folder holds what's the editor's own.

| File | What it's for |
| --- | --- |
| `mod.rs` | The editor (`Editor`) and its frame: the tab bar (the logo, File, whose menu has Open…, Save and Save as… with their keys, Back to the launcher and Quit Veer; Home; the level's name at the right), Home's ribbon (Edit: Undo and Redo, greyed when there's nothing to undo or redo, their hints naming the step; Create: Slime, added in the middle of the view; and Play, the one light button, which plays and pauses the game, at the right end), the Level slot on the left and Properties on the right (headers, and a note of what will be there), the centre's document tab over the viewport, the bottom panel under it (Library and Problems tabs, each with its note), and the status bar (Ready, what the last save, open, undo or redo said; the game's resolution and Veer's version). The edges between the slots drag, and a double-click puts one back. The keys: `Ctrl + Z` undoes, `Ctrl + Y` or `Ctrl + Shift + Z` redoes, `Ctrl + O`, `Ctrl + S` and `Ctrl + Shift + S` open and save. |
| `viewport.rs` | The viewport: the level drawn by the `render` crate at the game's own resolution (320 by 180), then scaled pixel-perfect or smooth (the switch in the top-right corner, with the zoom beside it) and the game's time in the top-left. Dragging with the middle or right button moves the camera, the wheel zooms towards the pointer, and a left click adds a slime. Every tick the slimes hop and the player walks (one undo step between other changes); while the game plays, the keys, mouse buttons and gamepad are handed to it (let go when the window loses focus). |
| `tests.rs` | Tests of the editor's sums and words: the game time, a ribbon button's hint. |
| `description.md` | This file. |

# Veer Game Engine

<img src="branding/logo.svg" width="96" alt="Veer's logo">

A small game engine for making 2D games, written in Rust, with its own scripting language, Veer.

Veer is built one small feature at a time. [PLAN.md](PLAN.md) says what it's for and the order of work, and [CLAUDE.md](CLAUDE.md) holds the rules for working on it.

So far: the launcher, which keeps Veer up to date, and a viewport drawing many sprites (layers, depth, sorting by feet) at the game's own resolution, scaled pixel-perfect or smooth, with a camera that moves and zooms, a game clock that plays and pauses, input as named actions from keys or a gamepad, entities with parents and children, levels saved and opened as text, and undo and redo of every change: stage A, the foundations, is done. Stage B, the editor, has begun: its shell is laid out to the project lead's design (tab bar, ribbon, the Level and Properties slots, the bottom panel and the status bar). The shared parts every panel uses are in: text and number boxes, dropdowns with search, checkboxes, renaming in place. In the viewport, things are picked with a click or a box, moved by dragging, deleted, duplicated and framed. The Level list shows its entities as a tree, picked, renamed in place and dragged under one another. Properties shows a picked entity's place, turn, size, mirroring, picture and tint, each change one undo step. The Library shows the level's folder, its files keeping their IDs however they're renamed, inside or outside the editor; pictures are dragged from it into the level. Pictures are cut into pieces on a grid, and a sprite shows one piece. Clips are made from cut pictures and edited on their own page: frames, speed, directions, frame events and looks. Next: painting tile maps.

# Choices to review

Stage B was built while the project lead was away, so choices they'd normally make were made by the builder: whatever the earlier engine, Solis, already does where it has the same thing, otherwise the builder's recommendation. Each is written here with the alternatives, so it can be kept or changed. Each pull request names its own too.

## Step 11: the editor's shell

1. **Only the tabs that have something behind them.** The tab bar shows File and Home; Library, Animate and the rest arrive with their features. *Alternatives:* all the design's tabs from the start, greyed or with a "coming soon" page. *Why:* an empty tab is a promise with nothing behind it, and the design's tabs for 3D, shading and the rest may never be Veer's.
2. **No command search and no ribbon-collapse chevron yet.** *Alternatives:* build the search box now, with nothing much to find. *Why:* there are only a handful of commands; the search earns its place once there are many.
3. **Create › Slime** adds a slime in the middle of the view, since the slime is the only picture there is. A left click in the view still adds one, until selecting arrives (step 13). *Alternatives:* drop the click now. *Why:* nothing is lost between steps.
4. **Play is one light button that plays and pauses** (it reads Pause while the game runs), replacing the Playing / Paused switch in the view's corner; the game's time stays in the corner. Stop arrives with play mode (step 21), as in Solis. *Alternatives:* Play and Pause as two buttons now.
5. **The status bar takes the messages** ("Saved Level.vge", "Undid: Add a slime") that sat in the view's corner, after Ready; its right end shows the game's resolution and Veer's version. *Alternatives:* keep the messages in the view.
6. **The slots' sizes are in points** (Level 250, Properties 320, the bottom panel 243: the design's at 1440 × 900), kept within limits (sides at least 180, the view at least 240 wide and 120 tall), narrowed alike when the window is too narrow. Dragged sizes last while Veer runs; they aren't saved yet. A double-click on an edge puts it back. *Alternatives:* Solis's shares of the window; saving the sizes between runs. *Why:* the smallest version that drags; saving comes with Preferences.
7. **The bottom panel doesn't fold yet** (Solis's `Ctrl + Space`). *Why:* nothing in it needs the room back yet.

## Step 12: the shared parts

1. **Properties shows "The game" card while nothing is picked**: the game's resolution, pixels a unit and scaling, with a button that puts them back. They're the first panel to use the new fields, and they'll move into the project's settings when projects arrive (step 22). They aren't saved yet, and changing them isn't an undo step. *Alternatives:* Solis's File › Project settings page now; no card until selecting arrives. *Why:* the parts are proved in real use, in the slot that would otherwise be empty.
2. **The parts made now**: text box, number box, dropdown (with a box to find a choice once the list is longer than six, as Solis), checkbox, icon button, renaming in place, and Properties' card and row. **Left for when a panel needs them:** the toggle switch, slider, chips, the facing pad and the dialog card. *Why:* rule 3, only what features need; the checkbox and renaming are used by the next panels (steps 14 and 15).
3. **A number box's number sits in the middle of its box**, as egui's draggable number does, where the design draws it at the left. The whole box can be dragged across. *Alternatives:* at the left, with only the number itself draggable.
4. **Renaming in place keeps the new name on Enter or a click elsewhere, and leaves it on Esc**, as in Solis. An empty name, or the same one, changes nothing.
5. **Typed numbers are read leniently**: a comma for the point, spaces, and a unit after it ("16 px") are fine; words aren't, and leave the number as it was.

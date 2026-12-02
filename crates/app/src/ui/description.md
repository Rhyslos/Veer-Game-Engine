# app/src/ui

The interface's look and its shared parts, remade from the earlier engine's a piece at a time, as features need them (`CLAUDE.md`, rule 3). Every window is built from these, never its own version.

| File or folder | What it's for |
| --- | --- |
| `mod.rs` | Lists the parts. |
| `theme.rs` | The look: the design's colours (`colour`), sizes (`size`, with the launcher's own in `size::launcher`), and type (`text`, Inter at four weights), and `apply`, which gives the window its fonts and colours and dropdown menus their frame. Only what Veer draws so far. |
| `widgets.rs` | The shared parts: the plain and primary buttons, a menu row down the side (`menu_item`), a page's heading with its buttons (`page_head`), a card, words (`label`, `sentence`, `words`), the logo in its light tile, a tab in the editor's tab bar, and a dropdown menu's rows (`menu_row`, with its key at the right) and the line between groups (`menu_line`), and a segmented switch (`segmented`). |
| `icons/` | The icons: small line drawings kept as path text and drawn sharp at any size. See its `description.md`. |

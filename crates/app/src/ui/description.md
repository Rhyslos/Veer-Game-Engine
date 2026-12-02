# app/src/ui

The interface's look and its shared parts, remade from the earlier engine's a piece at a time, as features need them (`CLAUDE.md`, rule 3). Every window is built from these, never its own version.

| File or folder | What it's for |
| --- | --- |
| `mod.rs` | Lists the parts. |
| `theme.rs` | The look: the design's colours (`colour`, with `mix` for the accent laid over a surface), sizes (`size`, the editor's frame among them, with the launcher's own in `size::launcher`), and type (`text`, Inter at four weights), and `apply`, which gives the window its fonts and colours and dropdown menus their frame. Only what Veer draws so far. |
| `widgets.rs` | The shared parts: the plain and primary buttons, a menu row down the side (`menu_item`), a page's heading with its buttons (`page_head`), a card, words (`label`, `sentence`, `words`), the logo in its light tile, a tab in the editor's tab bar, and a dropdown menu's rows (`menu_row`, with its key at the right) and the line between groups (`menu_line`), and a segmented switch (`segmented`). |
| `fields.rs` | The shared fields every panel uses: the text box (`text_box`), the number box (`number_box`, typed after a click or dragged across, kept in its range, with an axis letter and a unit if it has them; `read_number` reads what's typed leniently), the dropdown (`dropdown`, with a box to find a choice once the list is longer than a handful, six), the checkbox, the icon button, renaming a row in place (`rename_in`: Enter or a click elsewhere keeps the new name, Esc leaves it), and Properties' card and row (`card`, `row`, `share_of`). Each is a dark box 24 tall whose border turns to the accent while the keyboard is in it. |
| `fields_tests.rs` | The fields' tests: typed numbers read, choices found, renames kept or left, and each field used as a person would, in a window with no screen: typing, dragging, clicking, picking from a list and finding in a long one; fuzz tests of typed numbers. |
| `frame.rs` | The editor's frame: `place`, the arithmetic of where the tab bar, ribbon, side slots, centre, bottom panel and status bar go (the slots as dragged, within their limits, and never inside out); the lines between them; the three edges that drag (`drag_edges`, a double-click putting one back); a column's header (`column_head`), an empty panel's note, a document tab (`doc_tab`), a bottom panel's tab (`bottom_tab`) and the status bar's dot. |
| `frame_tests.rs` | Tests of `place`: the design's window as drawn, limits, sizes that aren't numbers, narrow windows, and a random test that nothing is ever inside out or outside the window. |
| `ribbon.rs` | The ribbon's parts: a group (its buttons, its label underneath, a line after it), the group at the right end (Play's), a large button (an icon over a word, lit while on), the light Play button, and a small row (an icon and a word). |
| `icons/` | The icons: small line drawings kept as path text and drawn sharp at any size. See its `description.md`. |

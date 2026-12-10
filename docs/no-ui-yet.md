# Tools without a UI yet

Everything the engine can already do that has no way to be done, set or seen in the editor, or only part of one. When one of these gets its UI, **build the UI on the tool that's here; don't make the tool again.** Each entry says where the tool lives.

Keep this list current: a change that adds a tool with no UI adds it here, and a change that gives one a UI takes it off (CLAUDE.md, section 2).

Checked against the code on 2026-12-10, after pull request 195.

## 1. Set nowhere at all

The engine has it; nothing in the editor sets it, and game code can't either.

| Tool | What it does | Where it lives | UI it could get |
|---|---|---|---|
| **The random seed** | Every Play starts game code's random numbers from the same seed, 1, so it plays the same each time. | `scene::SEED`; `Bridge::veer_with_tiles` | Random seed on The game card, with "The same each Play" (approved, being built). |
| **The steepest walkable slope** | 50°: steeper lines of ground are walls to a walker. | `game::moving::STEEPEST` | Steepest slope on The game card (approved, being built). |


## 2. Only game code can do it

There's no button or field for these in the editor. That's often right (they happen while playing), but each is a tool a visual way could use later.

| Tool | Game code | Where it lives | UI it could get |
|---|---|---|---|
| Moving against colliders, and what it touched | `entity.move`, `isOnGround`, `hitWall`, `hitCeiling` | `World::move_by` (`crates/game/src/moving.rs`) | A ready-made character component (walk, jump, gravity as settings), as a recipe or a kit. |
| Dropping through one-way platforms | `entity.dropDown()` | `World::drop_down` | A setting on that character component ("Down and Jump drops through"). |
| Changing collider layers while playing | `entity.layers` | `bridge/colliders.rs` `layers`/`set_layers` | Layers are set in the Collider card already; while playing, only code changes them. Layer **names** (numbers only today): a Layers card in Project settings (approved, being built). |
| What blocks at a point | `Colliders.at(point)` | `World::blocks_in` | A debug readout under the mouse while playing. |
| What's in a zone now | `entity.inside()` | `bridge/zones.rs`; `Context::inside` | Inside now on the Zone card while playing (approved, being built). |
| Line traces | `entity.lineTrace`, `Colliders.lineTrace`, a `Hit` | `World::ray` (`crates/game/src/rays.rs`) | Show › Line traces: each tick's traces drawn in the view while playing, hits marked. |
| Shaking the camera | `Camera.shake(intensity, seconds, camera)` | `World::shake` (`crates/game/src/cameras.rs`) | Try a shake on the Camera card while playing, to feel the numbers (approved, being built). |
| Switching the active camera while playing | (none yet: Active is ticked in the editor) | `World::active_camera` | A game-code call when a game needs it. |
| Painting tiles while playing | `entity.setTile`, `tileAt`, `cellAt` | `bridge/tiles.rs` `tile`/`set_tile`/`cell_at` | Painting is in the editor already; nothing more needed. |
| Hearing the engine's events | `link entity.Frame`, `ClipEnded`, `Landed`, `HitWall`, and a zone's `Entered`, `Exited`, `EnteredZone`, `LeftZone` | `bridge/looks.rs` `Context::hear` (a clip's), `bridge/colliders.rs` `move` (a move's), `bridge/zones.rs` `Context::notice` (a zone's), sent by `bridge/host.rs` `tell` and `send` | Frame events are made on the clips page; a "fired" flash there while playing could show them, and an events list in the Console while playing could show them all. |
| The game's own events | Veer's `event`, `send`, `link` | Veer itself | An events list while playing, as above. |
| Veer libraries | `import Button from "veer-kit";`, a library kept as a folder in the project's `libraries` folder | `game::code::root` leaves `libraries/` out; Veer finds the library by name | Copying a library's folder in is all it takes; a "New library" or "Add a library" in the Library panel when a game asks. |
| Changing clips, looks and facing while playing | `entity.clip`, `entity.look`, `entity.facing` | `bridge/looks.rs` | Set in Properties' Look card already; nothing more needed. |
| Reading input | `Input.isPressed`, `isHeld`, `isReleased`, `axis` | `game::input` | An input monitor while playing (what's held); Project settings › Input's test box shows one action outside play. |
| A component's fields the editor doesn't set: arrays, grids, data blocks, other modules, entities, `Vector3`s, `Rotation`s, `bigInt`s | Their starting values in code; Properties shows them as "set in code" | `game::code::Type::Other`; `code_cards.rs` `field_row` | An entity picker for an `Entity` field (as the Camera card's Follows), and rows for a list, when a game needs them. |
| A component's values while playing | Read and set only by the game's own code | `veer::host::Fields`, through `Hosted::fields` (not used yet) | Its card showing the values live while playing, typed values tried until Stop (approved, being built). |
| Changing the music while playing | `Sound.playMusic`, `setMusicVolume`, `stopMusic` | `bridge/sounds.rs`; `editor/sounds.rs` plays it | A level's own music is on its Level card; changing it mid-level is the game's own choice. |
| Sounds at a place | `Sound.play`, `Sound.playAt` (once each) | `bridge/sounds.rs` | A sound that loops at a place (a waterfall) would be a component of its own, when a game asks. |
| Hiding an entity | `entity.visible` | `bridge/looks.rs` | A Visible tickbox on the Look card, for something hidden as it starts (approved, being built). |
| Flashing a look | `entity.flash` | `bridge/looks.rs` | Nothing needed: a flash is a moment while playing. |
| Changing levels | `World.changeLevel(LevelFile.Cave)` | `bridge/things.rs`; `Bridge::take_level_wanted` | A zone's "Goes to level" option, when a game asks. |
| Saving and loading a game | `World.saveGame`, `loadGame`, `hasSave` | `bridge/things.rs`; `Bridge::modules_on`, `load_game` | Nothing needed: when to save is the game's own choice. |
| States and timers | Veer's states; a component's timers, heard as `TimerFinished` | `bridge/clock.rs` | A timer's time left among the live values while playing (approved, with them). |
| Making and removing entities, and reaching their components | `World.make`, `entity.remove`, `get`, `has`, `all`, `parent`, `children` | `bridge/things.rs`, `bridge/entity.rs` | Nothing needed: these happen while playing. |
| Where the mouse points in the world | `Input.pointer()` | `bridge/bones.rs` | Nothing needed. |
| Turning bones while playing | `entity.turnBone`, `aimBone`, `boneAt`, `boneEnd`; `Input.pointer()` | `bridge/bones.rs`; `OnEntity::turns` | Bone clips on the Skeleton page (2D bones, step 3). |

## 3. Set in the editor, but only as numbers (not seen or dragged in the view)

| Tool | Set today | Where it lives | Visual way it could get |
|---|---|---|---|
| A line collider's points (hills and slopes) | Typed a row per point on the Collider card | `Shape::Line` (`crates/game/src/colliders.rs`); `collider_card` (`crates/app/src/editor/properties.rs`) | Handles on each point in the view to drag, add and remove points (approved, being built). |
| A box collider's size and offset | Typed on the Collider card | `Shape::Box`; `collider_card` | Handles on the green box's edges in the view (approved, being built). |
| A camera's dead zone | Typed on the Camera card | `Camera::dead_zone`; `camera_card` | The dead zone drawn inside the camera's frame, its edges dragged. |
| A camera's Stays inside | Picked on the Camera card | `Camera::stay_inside` | The map's edges drawn when the camera is picked. |
| Parallax scroll | Typed on the Parallax card | `game::parallax::Parallax`; `parallax_card`; `scene::layer_sprites` | A slider on the view that pans a pretend camera so layers can be seen drifting while stopped. |
| A collider's layers | Sixteen numbered squares | `Collider::layers`; `fields::layers` | Names for layers (approved, being built), and "shows only layer N" in Show. |

## 4. In the editor, but only by key, search or Console

| Tool | How it's reached | Where it lives | Button it could get |
|---|---|---|---|
| Pick nothing | `Esc`, or Search | `Command::Deselect` | None needed: clicking on nothing does it. |
| Everything Search can run | `Space`, or typed on the Console's command line (`help` lists them) | `search::COMMANDS` (`crates/app/src/editor/search.rs`) | Most have buttons; this is the place to check which don't. |

## 5. Happens, but only at a moment you can't choose

| Tool | When it happens | Where it lives | Way it could be shown or run |
|---|---|---|---|
| Copies following their file | Only when their level is opened again (copies' children are grafted from their files on opening) | `copies::expand` (`crates/app/src/editor/copies.rs`) | "Update from its file" in the Copy card's menu (approved, being built), or copies refreshing when their file is saved in another tab. |
| A copy's own parts being worked out | When the level saves (Properties' Copy card shows them live, though) | `copies::own_parts` | Nothing needed. |

# Game code's library

What Veer code can use in Veer Game Engine. The Veer language itself stays apart from the engine (its rulebook's section 18, "Running inside a host"): everything here is the engine's own library, added like an API, never new words in the language.

Decided by the project lead (2026-12-02). Only what a game's first character needs so far; more is added as games ask for it, each call through the bridge's one fixed list (`crates/game/src/bridge.rs`).

## A module's entity

A module put on an entity reaches it through `entity`, a field the engine fills:

```
module Walker {
    update {
        entity.position +: [1, 0] * delta;
    }
}
```

- **Its parts are fields, changed with `:`** like any other value: `entity.position` (a `Vector2`), `entity.turn` (degrees, anticlockwise), `entity.size` (1 as made) and `entity.mirrored` (`true` or `false`). A child's are relative to its parent.
- **Turns are in degrees,** as every rotation in Veer is; the engine keeps its own measure underneath.

## Input

Read by the game's own action names, made in the editor and brought in with `import Action from "game";`:

```
import Input, Action from "game";

module Gun {
    update {
        is Input.isHeld(Action.Fire)? then {
            shoot();                       -- full auto: every tick it's held
        }
    }
}
```

- **`Input.isPressed(action)`**: `true` on the one tick the action starts (a jump, a single shot).
- **`Input.isHeld(action)`**: `true` on every tick it's down (charging, running, full-auto fire).
- **`Input.isReleased(action)`**: `true` on the one tick it's let go (letting a charged jump go).
- **`Input.axis(action)`**: a `Vector2`, each part from -1 to 1 (a stick, or keys for moving).
- A misspelt action is a mistake before the game runs, since `Action` holds only the game's own actions.
- **An action's name must be one Veer can use:** letters, digits and `_`, starting with a letter, and not one of Veer's own words (`end`, `is`, `wait` and the rest). One that isn't is left out of `Action`, with a note saying so; the others still work.

## Clips

An entity whose look plays clips (chosen in Properties) is steered by its own clips' names, brought in with `import Clip, Look, FrameEvent, Facing from "game";`:

```
import Input, Action, Clip, FrameEvent from "game";

module Walker {
    update {
        Vector2 move: Input.axis(Action.Move);
        is move == [0, 0]? then {
            entity.clip: Clip.Idle;
        } or {
            entity.clip: Clip.Walk;
        }
        is entity.heard(FrameEvent.Step)? then {
            print("step");                 -- a foot landed
        }
    }
}
```

- **`entity.clip`**: the clip its look plays. Setting another starts it from its first frame; setting the one playing carries on, so it can be set every tick.
- **`entity.look`**: the clips' look it's shown in (`Look.Red`); `nothing` for the clips' own picture.
- **`entity.facing`**: the way it faces (`Facing.Right`, `Facing.Down`, `Facing.UpLeft` and the rest), for clips made to face four or eight ways; the nearest way the clip has is shown.
- **`entity.heard(event)`**: `true` on the tick a frame with that event comes to show (a foot landing, a sword's swing hitting), once each time.
- `Clip`, `Look` and `FrameEvent` hold the names in the game's own clips files, so a misspelt one is a mistake before the game runs, as with `Action`. A name Veer can't use is left out, with a note saying so.
- An entity whose look plays no clips has no clip: reading gives `nothing`, and setting changes nothing. A clip that isn't in the entity's own clips file shows the placeholder slime.

## Tiles

An entity with a tile map reads and paints its cells by the game's own tile names, brought in with `import Tile from "game";`:

```
import Input, Action, Tile from "game";

module Hoe {
    update {
        is Input.isPressed(Action.Jump)? then {
            Vector2 cell: entity.cellAt([3.5, 0.5]);
            is entity.tileAt(cell) == Tile.Grass? then {
                entity.setTile(cell, Tile.Soil);  -- dug, ready for seeds
            } or {
                entity.setTile(cell, nothing);    -- anything else is cleared
            }
        }
    }
}
```

- **A cell is a `Vector2` of whole numbers,** across and up from the map's place: `[0, 0]` is the cell at its place, `[-1, 0]` the one to its left. A cell given in fractions is the one they fall in.
- **`entity.tileAt(cell)`**: the tile the cell shows, or `nothing` for an empty cell, and for a tile `Tile` doesn't hold (a name Veer can't use, or one no longer a piece of the level's tile maps' pictures).
- **`entity.setTile(cell, tile)`**: paints the cell with a tile, or empties it with `nothing`.
- **`entity.cellAt(point)`**: the cell a point in the world is in, however the map is moved, turned or sized: the cell under a player's feet, or where the mouse points. Asked of an entity with no tile map, it's a mistake that says so.
- `Tile` holds the names of the pieces of the pictures the level's tile maps use (their tilesets), so a game can paint a tile no cell shows yet. A misspelt one is a mistake before the game runs, and a name Veer can't use is left out, with a note saying so, as with `Clip`.
- An entity with no tile map has no tiles: `tileAt` gives `nothing`, and `setTile` changes nothing. What the game paints is put back when it stops, as everything it does is.

## Colliders

Game code asks what blocks at a point in the world, brought in with `import Collider, Colliders from "game";`:

```
import Collider, Colliders from "game";

module Patrol {
    has {
        float way: 1;                      -- 1 walking right, -1 left
    }
    update {
        Vector2 ahead: entity.position + [way * 0.5, -0.25];
        is Colliders.at(ahead) == nothing? then {
            way: -way;                     -- no ground ahead: turn round
        }
        entity.position +: [way * 2, 0] * delta;
    }
}
```

- **`Colliders.at(point)`**: `Collider.Solid` if anything solid is at that point, `Collider.OneWay` if only one-way colliders are (solid only from above, like a platform to jump up through), `nothing` if nothing blocks there.
- Colliders are made in the editor (Properties' Collider card): a box, or a tile map's painted cells. A box stays upright however its entity is turned.
- Asking is cheap: colliders are found through a grid of what's where, so a thousand units can each ask every tick.

## Ticks

The game moves in ticks: `update`, timers and waiting code run once a tick, not once a drawn frame, so a game plays the same however fast the screen draws. **60 ticks a second unless the game's settings say otherwise,** for a particular feel. `delta` is always one tick's length.

## Random numbers

`Random` uses the engine's seeded numbers, so a game plays the same every run.

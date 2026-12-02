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

## Ticks

The game moves in ticks: `update`, timers and waiting code run once a tick, not once a drawn frame, so a game plays the same however fast the screen draws. **60 ticks a second unless the game's settings say otherwise,** for a particular feel. `delta` is always one tick's length.

## Random numbers

`Random` uses the engine's seeded numbers, so a game plays the same every run.

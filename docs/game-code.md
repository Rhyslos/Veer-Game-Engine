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

## Ticks

The game moves in ticks: `update`, timers and waiting code run once a tick, not once a drawn frame, so a game plays the same however fast the screen draws. **60 ticks a second unless the game's settings say otherwise,** for a particular feel. `delta` is always one tick's length.

## Random numbers

`Random` uses the engine's seeded numbers, so a game plays the same every run.

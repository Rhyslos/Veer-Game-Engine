# game/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The crate's front door: what it offers the rest of Veer. |
| `clock.rs` | The game's clock (`Clock`). The game moves in fixed steps, ticks, 60 a second however fast the screen draws, so it plays at the same speed on every computer and the same way every time. Each frame the clock is told how much real time passed and says how many ticks to run (none while paused, at most five, dropping the rest after a long stall). It also keeps the game's time, its speed, and how far into the next tick it is. |
| `input.rs` | The game's input as named actions (`Actions`): game code asks about Move or Jump, never keys. An action is a button (any of its inputs down) or an axis (keys for each way, and sticks, at most 1 long so diagonals aren't faster). Inputs are named as text: `W`, `Space`, `Up`, `Mouse Left`, `Pad A`, `Pad LeftStick`. `Devices` is fed what the keyboard, mouse and gamepad do as it happens, and `sample` turns that into one tick's `Frame`: each action held, pressed or released, and an axis's two numbers. A tap between two ticks is still a press. The ready-made actions: Move (W A S D, the arrows, the left stick, the pad's arrows) and Jump (Space, the pad's A). |
| `input_tests.rs` | The input's tests: presses, holds and releases, taps between ticks, keys and the pad setting off the same action, diagonals, a resting stick, letting everything go. |
| `tests.rs` | The clock's tests: a second is 60 ticks at any drawing speed, half speed, pausing, a long stall, nonsense times. |

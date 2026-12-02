# game/src

| File | What it's for |
| --- | --- |
| `lib.rs` | The crate's front door: what it offers the rest of Veer. |
| `clock.rs` | The game's clock (`Clock`). The game moves in fixed steps, ticks, 60 a second however fast the screen draws, so it plays at the same speed on every computer and the same way every time. Each frame the clock is told how much real time passed and says how many ticks to run (none while paused, at most five, dropping the rest after a long stall). It also keeps the game's time, its speed, and how far into the next tick it is. |
| `tests.rs` | The clock's tests: a second is 60 ticks at any drawing speed, half speed, pausing, a long stall, nonsense times. |

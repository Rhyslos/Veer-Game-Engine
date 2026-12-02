# Scale

The sizes Veer is built towards are in [PLAN.md](../PLAN.md), "Where it's headed": big open worlds, 1,000 units at once, and co-op over a network. This page measures what's built against them. It's updated at each stage's end.

## How it's measured

```
cargo test --release -p app scale -- --ignored --nocapture --test-threads 1
```

Each number is the middle of several runs, on the build machine (2 cores, no graphics card). A frame has 16.7 ms at 60 frames a second, and the game's code, physics and drawing all share it, so the engine's own part of a frame should stay under about 4 ms.

## The numbers

### End of stage B (2026-12-02)

| What | Time |
| --- | --- |
| Drawing 1,000 units, a frame | 0.20 ms |
| Drawing a 300 × 300 tile map (90,000 cells), a frame | **14.49 ms** |
| An undo step in a world of 10,000 entities, the whole world compared | 0.35 ms |
| The same step, naming what changed | under 0.01 ms |
| Copying the world, as Play does (10,000 entities) | 1.36 ms |
| Saving a level of 10,000 entities and 90,000 tiles | 18.35 ms |
| Opening it | 107.35 ms |

### Step 23, the bridge (2026-12-02)

| What | Time |
| --- | --- |
| Game code reading and moving 1,000 units through the bridge, a tick | 0.68 ms |

### Step 24, Veer game code (2026-12-02)

| What | Time |
| --- | --- |
| Veer modules moving 1,000 units (input, position and turn), a tick | 3.75 to 4.2 ms |

Before a fix in the bridge's loop guard (it read the computer's clock at every call game code made), the same took 6 to 10 ms.

## What already fits

- **The game moves in fixed ticks** (60 a second), apart from how fast frames are drawn. Needed for co-op: every machine steps the same.
- **Input goes through named actions,** not keys. Over a network, players send actions.
- **Entities are known by a slot and a generation,** so an ID never points at the wrong thing after one is removed, and IDs can be sent between machines.
- **Tile maps are kept in 16 × 16 chunks,** shared until changed: an undo step on a big map costs only the chunks it touched.
- **The Library reads the project's folder on its own thread,** and Problems checks a file only when it changes.
- **Drawing 1,000 units** takes a fifth of a millisecond.
- **Game code moving 1,000 units** through the bridge takes under a millisecond a tick.
- **Game code is the same every run:** it moves in ticks, gets its random numbers from a seed, and can't read the computer's clock.

## What will need work

None of these hold up making a game today. Each says when it's likely to matter; it's fixed then, when a game needs it, not before.

1. **Every tile cell is turned into a sprite every frame, on screen or not.** A 300 × 300 map takes almost a whole frame. A 100 × 100 map, more typical, takes about a tenth of that. *Done with step 26:* only the chunks in the camera's view are drawn (view culling), which chunked tile maps already allow.
2. **Everything is sorted and sent to the graphics card every frame.** Fine at thousands, not at a big world's hundreds of thousands. *With steps 26 and 27:* only what's in view is sorted and sent, tiles first, then entities through the grid of what's where.
3. **The thing under the mouse is found by trying every entity.** Fine in the editor at today's sizes. *With the colliders (step 27):* a grid of what's where, shared by picking, colliders, rays and "what's near".
4. **The Level list is drawn whole every frame.** *Before levels hold thousands of entities:* only the rows in view.
5. **A level is one file, read and written whole.** Opening 10,000 entities and 90,000 tiles takes a tenth of a second, fine for a level, not for an open world. *With rooms (after Firefight):* a big world is saved as chunks, loaded around the player.
6. **Play copies the whole world.** 1.4 ms for 10,000 entities, once, when Play is pressed: fine.
7. **Some undo steps compare the whole world** rather than naming what changed. 0.35 ms at 10,000: fine; steps from big tools should name their slots, as painting does.
8. **Same inputs, same game:**
   - the level file numbers entities through an unordered map; the written file comes out the same, but game code mustn't come to depend on such orders;
   - game code gets its random numbers from the engine, seeded, and has no way to read the computer's clock (done with the bridge, step 23);
   - Luau's tables of mixed keys can be walked in any order. *With the Veer language (step 24):* game code mustn't come to depend on it.
9. **1,000 units moving and fighting** can't be measured whole yet: there's no collision or path-finding. Game code reading and moving 1,000 units through the bridge is in the scale check (step 23); the rest is *added* as each arrives (steps 27, 28, 42).
10. **Veer game code costs about 4 µs a module a tick:** 1,000 units moving take about 4 ms of a tick's 16.7 ms, where plain Luau takes 0.3 ms. Most of it is Veer's own care for each module's `update` (catching a problem so the rest carry on, code that waits), the rest reaching the entity through the engine's calls. Fine for the games on the "done" list; *when a game has hundreds of units* (the strategy target), Veer's runtime gets a faster path for an `update` that can't wait or fail partway, and entities' parts are read once a tick instead of at every use.


# The plan

## What Veer is

Veer is a game engine for making 2D games, written in Rust. Games are written in **Veer**, its own scripting language, made only for making games.

Veer is a fresh start after an earlier engine grew too big to follow. It's built so the project lead understands every part: one small feature at a time, each tried as soon as it's built.

## The games it's for

Veer is judged by the games it makes well:
- a farming and life game (single player): crops through the seasons, a town of villagers to get to know, mines below;
- a platformer;
- a 2D combat game: a platformer with sword fighting, or a side-view shooter.

Once those can be made, Veer has most of what any 2D game needs.

## How work is done

1. **The project lead asks for one small feature,** such as "cut pictures from a sheet".
2. **It's built in its smallest useful version,** with as little code as possible.
   - It's made as a reusable part.
   - Anything already built (a button, a text box) is reused, never made again.
3. **The project lead tries it straight away.** It's done when it works as intended, and only then does the next feature start.
4. **It grows later,** when a game needs more from it.

**The earlier engine is a parts bin.** Where it already has a working part, the part is copied over and cut down to what the feature needs, rather than written again from nothing. Its code holds fixes for problems that would otherwise be met again.

## Order

Games are made possible cheapest first:
1. **The base:** a window, pictures and sprites on screen, the camera, input, tile maps, sound, and the editor to place things. These don't need game code, so they come first while the Veer language takes shape.
2. **Game code in Veer.**
3. **The platformer.**
4. **The 2D combat game.**
5. **Dialogue, built in full:** the one system worth going all out on.
6. **The farming game.**

**The first feature:** a window with one sprite on screen. The rebuild's full order, feature by feature, is in [docs/rebuild.md](docs/rebuild.md).

## The Veer language

- **Built for game code only,** not as a general-purpose language.
- **Runs on Luau.** Veer's own compiler reads and checks the code, and turns it into Luau. While working, a change reloads at once. In a finished game, the code is compiled ahead and packed inside the executable.
- **Ready to be compiled to Rust later,** if it's ever needed. To keep that door open:
  - it stays statically typed;
  - its numbers follow Veer's own rules, not Luau's;
  - nothing in it leans on Luau tricks;
  - the engine's calls are one fixed list;
  - small test programs with expected output prove each version behaves the same.

## Not now

- **3D.**
- **Multiplayer.**
- **Games that play the same on several cores or machines:** game code runs on one core.
- **Game code in Rust or Lua:** Veer is the only game language.

Each can come back when a game needs it.

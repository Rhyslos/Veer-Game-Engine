# Reaching and bone clips, mocked up

The Skeleton page's next two parts, signed off by the project lead on 2026-12-10 for Alpha 1's Milestone 1. The yellow notes explain the picture; they aren't part of the design.

| File | What it is |
|---|---|
| `skeleton.png` | The mock-up: the picked forearm's card with Reaches for, Grip and Elbow, the arm drawn holding a grip on the gun (a green cross), and the bone clips strip under the page (a clip's name, + Clip, its length, Loop, play, ◆ Key, and its poses on a timeline). |
| `skeleton.html` | The page the picture was drawn from, to draw it again after a change. |

## What was decided with it (the project lead, 2026-12-10)

- **Reaching is set on the hand's bone:** it and its parent turn so its end holds a grip on another bone, the elbow bending the way set. A soldier's arms follow the gun wherever game code points it.
- **A bone clip is whole poses at moments,** the bones turning smoothly between them; saved in the skeleton file, played like clips are now, and by game code.

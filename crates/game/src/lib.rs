//! The running game: the clock that drives it, its input as named
//! actions, its entities, levels saved as text, undo and redo,
//! sprites' clips, and tile maps.
//! It knows nothing of drawing or the editor: games ship without the
//! editor, and the renderer only draws what it's handed.

pub mod clips;
mod clock;
pub mod history;
pub mod input;
pub mod level;
pub mod tiles;
pub mod world;

pub use clock::{Clock, MOST_TICKS_A_FRAME, TICKS_PER_SECOND};
pub use world::World;

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "input_tests.rs"]
mod input_tests;

#[cfg(test)]
#[path = "world_tests.rs"]
mod world_tests;

#[cfg(test)]
#[path = "level_tests.rs"]
mod level_tests;

#[cfg(test)]
#[path = "history_tests.rs"]
mod history_tests;

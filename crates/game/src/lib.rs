//! The running game: the clock that drives it, its input as named
//! actions, its entities, and levels saved as text.
//! It knows nothing of drawing or the editor: games ship without the
//! editor, and the renderer only draws what it's handed.

mod clock;
pub mod input;
pub mod level;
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

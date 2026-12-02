//! The running game: the clock that drives it, and later its entities.
//! It knows nothing of drawing or the editor: games ship without the
//! editor, and the renderer only draws what it's handed.

mod clock;

pub use clock::{Clock, MOST_TICKS_A_FRAME, TICKS_PER_SECOND};

#[cfg(test)]
mod tests;

//! Play and stop in the editor. Play keeps a copy of the level and starts
//! the game's clock from nothing; the game then runs in the view (the
//! slimes hop, the player walks and jumps). Pause holds it, Step runs one
//! tick while it's held, and Stop puts the copy back, so nothing the game
//! did is kept, and the clock goes back to nothing. While the game runs,
//! the level can't be changed: what's picked can still be looked at.

use super::Editor;
use game::world::World;

/// The level as it was when Play was pressed, while the game runs.
#[derive(Debug, Default)]
pub(super) struct PlayState {
    before: Option<World>,
}

impl PlayState {
    /// Whether the game is running (playing or paused).
    pub(super) fn running(&self) -> bool {
        self.before.is_some()
    }

    /// Starts running: keeps a copy of `world` as it is.
    pub(super) fn start(&mut self, world: &World) {
        self.before = Some(world.clone());
    }

    /// Stops running: the level as it was when it started, if it was
    /// running.
    pub(super) fn stop(&mut self) -> Option<World> {
        self.before.take()
    }
}

/// What a change to the level says while the game runs.
pub(super) const STOP_FIRST: &str = "Stop the game to change the level";

impl Editor {
    /// Whether the game is running, so the level can't be changed.
    pub(super) fn running(&self) -> bool {
        self.play.running()
    }

    /// Starts the game from the level as it is.
    pub(super) fn play(&mut self) {
        if self.running() {
            return;
        }
        self.play.start(&self.world);
        self.dragging = None;
        self.painting.tool = None;
        self.clock = game::Clock::default();
        self.follow_player();
        self.message = Some("Playing: Stop puts the level back as it was".to_string());
    }

    /// Holds the running game, or lets it go on.
    pub(super) fn pause(&mut self) {
        if self.running() {
            self.clock.paused = !self.clock.paused;
        }
    }

    /// Runs one tick of the held game.
    pub(super) fn step_once(&mut self) {
        if self.running() && self.clock.paused {
            let ticks = self.clock.step();
            self.run_ticks(ticks);
        }
    }

    /// Stops the game, putting the level back as it was when Play was
    /// pressed.
    pub(super) fn stop(&mut self) {
        let Some(before) = self.play.stop() else {
            return;
        };
        self.world = before;
        self.clock = stopped_clock();
        self.devices.release_all();
        self.selection.keep_in(&self.world);
        self.follow_player();
        self.message = Some("Stopped: the level is back as it was".to_string());
    }

    /// Runs `ticks` ticks of the game: each one, the player walks and
    /// jumps on the game's actions. Nothing it does is an undo step.
    pub(super) fn run_ticks(&mut self, ticks: u32) {
        for _ in 0..ticks {
            let frame = self.devices.sample(&self.actions);
            if let Some((id, player)) = &mut self.player {
                player.tick(&frame, self.clock.delta() as f32);
                if let Some(entity) = self.world.get_mut(*id) {
                    player.write_into(&mut entity.local);
                }
            }
        }
    }
}

/// The clock while the game is stopped: held at its start.
pub(super) fn stopped_clock() -> game::Clock {
    let mut clock = game::Clock::default();
    clock.paused = true;
    clock
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;

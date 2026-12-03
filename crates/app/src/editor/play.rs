//! Play and stop in the editor. Play keeps a copy of the level, starts
//! the game's clock from nothing and reads the game code; the game then
//! runs in the view, game code changing the level through the bridge each
//! tick (in the test scene, the player walks and jumps). A mistake in game
//! code holds the game and says where it is. Pause holds it, Step runs one
//! tick while it's held, and Stop puts the copy back, so nothing the game
//! did is kept, and the clock goes back to nothing. The level can be
//! changed while the game runs: each change is kept in the review list
//! (`review.rs`), to keep or throw away once stopped.

use super::Editor;
use crate::scene;
use game::bridge::ScriptError;
use game::world::World;

/// The level as it was when Play was pressed, while the game runs.
#[derive(Debug, Default)]
pub(super) struct PlayState {
    before: Option<World>,
}

impl PlayState {
    /// The level as it was when Play was pressed, while the game runs.
    pub(super) fn level_before(&self) -> Option<&World> {
        self.before.as_ref()
    }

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

/// What saving says while the game runs.
pub(super) const STOP_FIRST: &str =
    "Stop the game to save: changes made while playing wait in Changes";

impl Editor {
    /// Whether the game is running: changes go to the review list.
    pub(super) fn running(&self) -> bool {
        self.play.running()
    }

    /// Starts the game from the level as it is.
    pub(super) fn play(&mut self) {
        if self.running() {
            return;
        }
        // The game is seen in the level's view, so its tab comes forward.
        self.front_table = None;
        self.front_clips = false;
        self.play.start(&self.world);
        self.review.start(&self.world);
        self.looked_before_play = Some(self.camera.centre);
        self.dragging = None;
        self.painting.tool = None;
        self.clock = game::Clock::new(self.ticks_per_second);
        self.message = Some(
            "Playing: changes you make now wait in Changes, to keep or throw away".to_string(),
        );
        let actions: Vec<String> = self.actions.0.keys().cloned().collect();
        let clips = self.project_clips();
        let tiles = self.level_tiles();
        let tables = self.project_tables();
        match scene::game_code(&self.world, &actions, clips, &tiles, &tables) {
            Ok(mut bridge) => {
                bridge.set_ticks_per_second(self.ticks_per_second);
                bridge.set_pixels_per_unit(self.pixels.per_unit);
                self.game = Some(bridge);
            }
            Err(error) => self.game_code_failed(&error),
        }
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
        self.game = None;
        if let Some(centre) = self.looked_before_play.take() {
            self.camera.centre = centre;
        }
        self.review.stop();
        self.clock = stopped_clock();
        self.devices.release_all();
        self.selection.keep_in(&self.world);
        let waiting = self.review.changes.len();
        self.message = Some(match waiting {
            0 => "Stopped: the level is back as it was".to_string(),
            1 => "Stopped: 1 change made while playing waits in Changes".to_string(),
            n => format!("Stopped: {n} changes made while playing wait in Changes"),
        });
        if waiting > 0 {
            self.bottom_tab = super::BottomTab::Changes;
            if let Some(n) = self.review.picked {
                self.pick_change(n);
            }
        }
    }

    /// Runs `ticks` ticks of the game, the last of them the clock's
    /// latest: game code runs once each, on that tick's input, then the
    /// cameras follow what they follow. What it
    /// changes isn't an undo step, nor a change to review.
    pub(super) fn run_ticks(&mut self, ticks: u32) {
        let last = self.clock.ticks();
        for n in 0..u64::from(ticks) {
            let frame = self.devices.sample(&self.actions);
            let Some(bridge) = &mut self.game else {
                continue;
            };
            let tick = last + 1 + n - u64::from(ticks);
            match bridge.tick(&mut self.world, &frame, tick) {
                Ok(mut changed) => {
                    // Cameras follow what they follow, after game code.
                    let seconds = 1.0 / self.ticks_per_second.max(1) as f32;
                    let per_unit = self.pixels.per_unit.max(1.0);
                    let [w, h] = self.pixels.resolution;
                    let view = [w as f32 / per_unit, h as f32 / per_unit];
                    changed.extend(self.world.follow_cameras(seconds, view, per_unit));
                    for id in changed {
                        if let Some(entity) = self.world.get(id) {
                            self.review.game_changed(id, entity);
                        }
                    }
                }
                Err(error) => {
                    self.take_printed();
                    self.game_code_failed(&error);
                    return;
                }
            }
        }
        self.take_printed();
        self.look_through_game_camera();
    }

    /// How far the game's camera has moved since Play was pressed, shakes
    /// and all, for parallax layers: nothing while stopped, or with no
    /// active camera.
    pub(super) fn camera_moved(&self) -> [f32; 2] {
        let Some(before) = self.play.level_before() else {
            return [0.0, 0.0];
        };
        let start = before
            .active_camera()
            .and_then(|c| before.world_transform(c))
            .map(|t| t.position);
        match (start, self.world.looking_at(self.clock.ticks())) {
            (Some(start), Some(now)) => [now[0] - start[0], now[1] - start[1]],
            _ => [0.0, 0.0],
        }
    }

    /// While playing, the view looks where the game does: through the
    /// level's active camera, shakes and all; with none, it's left alone.
    pub(super) fn look_through_game_camera(&mut self) {
        if !self.running() {
            return;
        }
        if let Some(at) = self.world.looking_at(self.clock.ticks()) {
            self.camera.centre = at;
        }
    }

    /// What game code printed, into the Console.
    fn take_printed(&mut self) {
        if let Some(bridge) = &mut self.game {
            for line in bridge.take_printed() {
                self.console.add(super::console::Level::Info, &line);
            }
        }
    }

    /// Game code made a mistake: it stops, the game is held, and the
    /// status bar says what and where.
    /// Every data table in the project (its `.vtable` files), each with its
    /// file's name, in the Library's order, for game code to read; one
    /// that can't be read is left out, the Console saying why.
    fn project_tables(&mut self) -> Vec<(String, game::tables::Table)> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        let mut tables = Vec::new();
        let mut unread = Vec::new();
        for entry in library.table_files() {
            let read = crate::files::read_text(&library.full_path(entry), game::tables::MAX_BYTES)
                .and_then(|text| game::tables::read(&text).map_err(|e| e.0));
            match read {
                Ok(table) => tables.push((entry.name().to_string(), table)),
                Err(why) => unread.push(format!(
                    "The table {} is left out of game code: it can't be read ({why}).",
                    entry.path
                )),
            }
        }
        for words in unread {
            self.console.add(super::console::Level::Warning, &words);
        }
        tables
    }

    fn game_code_failed(&mut self, error: &ScriptError) {
        self.game = None;
        self.clock.paused = true;
        let words = format!("Game code stopped: {error}");
        self.console.add(super::console::Level::Error, &words);
        self.console.last_said = Some(words.clone());
        self.message = Some(words);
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

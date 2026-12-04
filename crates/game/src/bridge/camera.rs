//! Cameras: shaking one. In game code, `Camera.shake`.

use super::context::{context, from_number, real};
use veer::mlua::{self, Lua};

/// Its module in game code's library.
pub(super) const LIBRARY: &str = "-- The game's camera: what it looks through.
export single module Camera {
    method shake(float intensity, float seconds, Entity camera: nothing) { }
}
";

/// Its side of game code's library in Luau: `Camera.shake(intensity,
/// seconds, camera)` shakes the active camera, or the one given, by up to
/// `intensity` units, dying away over `seconds`.
pub(super) const LUAU: &str = r#"
local V, E = ...

return {
	hosted = {
		Camera = {
			shake = function(_, intensity, seconds, camera)
				if intensity == nil or seconds == nil then
					V.stop("Camera.shake( … ) was given nothing: give it how strong and for how long, like `Camera.shake(0.3, 0.5)`.")
				end
				if not engine.shake(intensity, seconds, if camera == nil then nil else E.ids[camera]) then
					V.stop(
						"Camera.shake( … ) found no camera to shake: make one with Create › Camera and tick Active on its card, or give it a camera entity."
					)
				end
			end,
		},
	},
}
"#;

/// Adds this area's calls to the `engine` table.
pub(super) fn calls(lua: &Lua, engine: &mlua::Table) -> mlua::Result<()> {
    // Shakes a camera (the active one, for nothing) by up to `intensity`
    // units, dying away over `seconds`: whether there was one to shake.
    call!(lua, engine, "shake", |lua,
                                 (intensity, seconds, camera): (
        f64,
        f64,
        Option<f64>
    )| {
        let [intensity, seconds] = real("shake", [intensity, seconds])?;
        context(lua, |c| {
            let camera = camera.and_then(|n| from_number(&c.world, n));
            let ticks = (seconds.max(0.0) * f64::from(c.ticks_per_second)).round() as u64;
            let tick = c.tick;
            c.world.shake(camera, intensity as f32, ticks, tick)
        })
    });
    Ok(())
}

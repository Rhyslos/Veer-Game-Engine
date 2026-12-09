//! The scale check: how long the per-frame work takes at the sizes Veer is
//! built towards (PLAN.md, "Where it's headed"). Run at each stage's end,
//! in release, and kept in docs/scale.md:
//! `cargo test --release -p app scale -- --ignored --nocapture --test-threads 1`.

use crate::scene;
use game::history::History;
use game::tiles::TileMap;
use game::world::{Look, Transform, World};
use render::{PictureId, Sprite};
use std::hint::black_box;
use std::time::Instant;

/// The median of `runs` timings of `work`, in milliseconds.
fn time<T>(runs: usize, mut work: impl FnMut() -> T) -> f64 {
    let mut took: Vec<f64> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            black_box(work());
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    took.sort_by(f64::total_cmp);
    took[runs / 2]
}

/// A world of `units` slimes spread over a square, with a tile map of
/// `side` × `side` cells under them.
fn world(units: usize, side: i32) -> World {
    let mut world = World::default();
    for n in 0..units {
        let at = [(n % 40) as f32 * 2.0, (n / 40) as f32 * 2.0];
        let id = world.spawn(&format!("Slime {n}"), Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    if side > 0 {
        let ground = world.spawn("Ground", Transform::default());
        let mut map = TileMap::new("tiles", [16, 16]);
        for x in 0..side {
            for y in 0..side {
                map.set((x, y), Some("grass"));
            }
        }
        world.get_mut(ground).unwrap().tiles = Some(map);
    }
    world
}

/// What the game's picture shows at 1× (320 by 180 pixels, 16 to a unit)
/// with the camera on `centre`.
fn view(centre: [f32; 2]) -> scene::Seen {
    [
        [centre[0] - 10.0, centre[1] - 5.625],
        [centre[0] + 10.0, centre[1] + 5.625],
    ]
}

/// One frame's drawing work: the sprites built (a tile map's only in the
/// camera's view), then sorted as the renderer sorts them before
/// uploading.
fn frame(world: &mut World, seen: Option<scene::Seen>) -> usize {
    let found = seen.map(|view| (view, in_view(world, view)));
    let mut sprites: Vec<Sprite> = scene::sprites(
        world,
        1.0,
        16.0,
        found.as_ref().map(|(view, ids)| (*view, ids.as_slice())),
        [0.0, 0.0],
        PictureId::nth(0),
        |_, _| Some((PictureId::nth(0), None)),
        |_| None,
        |_| None,
        |_| None,
    )
    .into_iter()
    .map(|(_, s)| s)
    .collect();
    sprites.sort_by(|a, b| a.order(b));
    sprites.len()
}

/// The entities within `view`, found through the world's grid of what's
/// where, every picture 16 pixels square.
fn in_view(world: &mut World, view: scene::Seen) -> Vec<game::world::EntityId> {
    world.seen_in(scene::looked_for(view), 0, |_, entity, placed| {
        scene::area_of(
            entity,
            placed,
            16.0,
            |_, _| Some([16, 16]),
            [16, 16],
            |_| None,
            |_| None,
        )
    })
}

fn report(case: &str, ms: f64) {
    println!("scale | {case} | {ms:.2} ms");
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_1000_units() {
    let mut world = world(1_000, 0);
    report(
        "drawing 1,000 units, a frame",
        time(30, || {
            black_box(frame(&mut world, Some(view([40.0, 25.0]))))
        }),
    );
}

/// A world of `units` slimes in rows of 400, two units apart: 100,000
/// cover 800 by 500 units.
fn wide_world(units: usize) -> World {
    let mut world = World::default();
    for n in 0..units {
        let at = [(n % 400) as f32 * 2.0, (n / 400) as f32 * 2.0];
        let id = world.spawn(&format!("Slime {n}"), Transform::at(at));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    world
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_a_view_of_a_big_world() {
    let mut world = wide_world(100_000);
    let seen = Some(view([400.0, 250.0]));
    report(
        "drawing a view of 100,000 units, a frame, through the grid",
        time(30, || black_box(frame(&mut world, seen))),
    );
    report(
        "the same, every unit (as before the grid)",
        time(10, || black_box(frame(&mut world, None))),
    );
    // 1,000 of them moving each frame, wherever they are: only those are
    // placed in the grid again.
    let movers: Vec<_> = world.iter().map(|(id, _)| id).step_by(100).collect();
    let mut tick = 0;
    report(
        "1,000 of the 100,000 moving, the grid kept current and the view drawn, a frame",
        time(30, || {
            tick += 1;
            for id in &movers {
                let entity = world.get_mut(*id).unwrap();
                entity.local.position[0] += if tick % 2 == 0 { 0.5 } else { -0.5 };
            }
            black_box(frame(&mut world, seen))
        }),
    );
    let mut first = wide_world(100_000);
    report(
        "making the grid of 100,000 units (once, after opening a level or Stop)",
        time(1, || black_box(in_view(&mut first, view([0.0, 0.0])).len())),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_colliders_under_1000_moving_units() {
    use game::colliders::{Collider, NEW_BOX, Shape};
    // 1,000 units with box colliders over a 1,000 × 1,000 tile map with
    // its own collider, among 100,000 other units: each unit moves, then
    // asks what blocks just under its feet, every tick.
    let mut world = wide_world(100_000);
    let units: Vec<_> = world.iter().map(|(id, _)| id).step_by(100).collect();
    for id in &units {
        world.get_mut(*id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let ground = world.spawn("Ground", Transform::default());
    let mut map = TileMap::new("tiles", [16, 16]);
    for x in 0..1_000 {
        for y in 0..1_000 {
            map.set((x, y), Some("grass"));
        }
    }
    let entity = world.get_mut(ground).unwrap();
    entity.tiles = Some(map);
    entity.collider = Some(Collider::solid(Shape::Tiles));
    let mut tick = 0;
    report(
        "1,000 units moving and each asking what blocks under its feet, among 100,000 and a million-cell map, a tick",
        time(30, || {
            tick += 1;
            let mut found = 0;
            for id in &units {
                let entity = world.get_mut(*id).unwrap();
                entity.local.position[0] += if tick % 2 == 0 { 0.5 } else { -0.5 };
                let [x, y] = entity.local.position;
                found += world
                    .blocks_in([[x - 0.5, y - 0.1], [x + 0.5, y]], 16.0)
                    .len();
            }
            found
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_game_code_asking_what_blocks_under_1000_units() {
    use game::colliders::{Collider, NEW_BOX};
    // Each of 1,000 units asks through the bridge what blocks just under
    // its feet, every tick, among the others' box colliders.
    let source = "
        function tick()
            local solid = 0
            for _, id in engine.entities() do
                local x, y = engine.position(id)
                if engine.collider_at(x, y + 0.01) ~= nil then solid += 1 end
            end
        end
    ";
    let mut world = world(1_000, 0);
    let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
    for id in ids {
        world.get_mut(id).unwrap().collider = Some(Collider::solid(NEW_BOX));
    }
    let mut bridge = game::bridge::Bridge::new(source, "scale", 1).unwrap();
    let mut tick = 0;
    report(
        "game code asking what blocks under 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_game_code_moving_1000_units() {
    // Each unit read and moved through the bridge, every tick: what
    // game code steering 1,000 units costs before it thinks at all.
    let source = "
        function tick()
            local t = engine.time()
            for _, id in engine.entities() do
                local x, y = engine.position(id)
                engine.set_position(id, x + math.sin(t) * 0.01, y + engine.random() * 0.01)
            end
        end
    ";
    let mut world = world(1_000, 0);
    let mut bridge = game::bridge::Bridge::new(source, "scale", 1).unwrap();
    let mut tick = 0;
    report(
        "game code moving 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_veer_modules_moving_1000_units() {
    // The way games are written: a Veer module on each of 1,000 units,
    // reading the input and moving and turning its entity every tick.
    let source = "
import Input, Action from \"game\";

module Unit {
    update {
        Vector2 move: Input.axis(Action.Move);
        entity.position +: ([1, 0] + move) * delta;
        entity.turn +: 1;
    }
}
end
";
    let mut world = world(1_000, 0);
    let ids: Vec<_> = world.iter().map(|(id, _)| id).collect();
    let actions = vec!["Move".to_string()];
    let mut bridge = game::bridge::Bridge::veer(source, "units.vr", 1, &actions).unwrap();
    for id in ids {
        bridge.put_on(id, "Unit");
    }
    let mut tick = 0;
    report(
        "Veer modules moving 1,000 units, a tick",
        time(60, || {
            tick += 1;
            bridge
                .tick(&mut world, &game::input::Frame::default(), tick)
                .unwrap()
                .len()
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_drawing_a_big_tile_map() {
    let mut big = world(0, 300);
    report(
        "drawing a 300 × 300 tile map (90,000 cells), a frame, its chunks in view",
        time(30, || {
            black_box(frame(&mut big, Some(view([150.0, 150.0]))))
        }),
    );
    report(
        "the same, every cell (as before view culling)",
        time(10, || black_box(frame(&mut big, None))),
    );
    let mut huge = world(0, 1_000);
    report(
        "drawing a 1,000 × 1,000 tile map (a million cells), a frame, its chunks in view",
        time(30, || {
            black_box(frame(&mut huge, Some(view([500.0, 500.0]))))
        }),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_an_undo_step_in_a_big_world() {
    let mut world = world(10_000, 0);
    let mut history = History::new(&world);
    let first = world.iter().next().unwrap().0;
    report(
        "an undo step in a world of 10,000 entities (the whole world compared)",
        time(30, || {
            world.get_mut(first).unwrap().local.position[0] += 1.0;
            history.commit(&world, "Move");
        }),
    );
    report(
        "the same step, naming what changed",
        time(30, || {
            world.get_mut(first).unwrap().local.position[0] += 1.0;
            history.commit_slots(&world, "Move", &[first.slot()]);
        }),
    );
    report(
        "copying the world, as Play does",
        time(30, || black_box(world.clone())),
    );
}

#[test]
#[ignore = "the scale check, run at a stage's end"]
fn scale_saving_and_opening_a_big_level() {
    let world = world(10_000, 300);
    let mut text = String::new();
    report(
        "saving a level of 10,000 entities and 90,000 tiles",
        time(5, || text = black_box(game::level::write(&world))),
    );
    report(
        "opening it",
        time(5, || black_box(game::level::read(&text).unwrap())),
    );
}

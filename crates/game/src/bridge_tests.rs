use super::*;
use crate::input::{Actions, Devices};
use crate::world::{Look, Transform};

fn world_with(names: &[&str]) -> World {
    let mut world = World::default();
    for (n, name) in names.iter().enumerate() {
        let id = world.spawn(name, Transform::at([n as f32, 0.0]));
        world.get_mut(id).unwrap().look = Some(Look::new("slime"));
    }
    world
}

fn run(source: &str, world: &mut World, ticks: u64) -> Result<Vec<EntityId>, ScriptError> {
    let mut bridge = Bridge::new(source, "test", 1)?;
    let mut changed = Vec::new();
    for tick in 1..=ticks {
        changed = bridge.tick(world, &Frame::default(), tick)?;
    }
    Ok(changed)
}

#[test]
fn the_engine_table_holds_the_list_and_nothing_else() {
    let source = "
        local names = {}
        for name in engine do table.insert(names, name) end
        table.sort(names)
        found = table.concat(names, ' ')
    ";
    let bridge = Bridge::new(source, "test", 1).unwrap();
    let found: String = bridge.lua.globals().get("found").unwrap();
    let mut calls: Vec<&str> = CALLS.to_vec();
    calls.sort();
    assert_eq!(found, calls.join(" "));
}

#[test]
fn start_runs_once_and_tick_every_tick() {
    let source = "
        local starts, ticks = 0, 0
        function start() starts += 1 end
        function tick()
            ticks += 1
            engine.set_position(engine.find('A'), starts, ticks)
        end
    ";
    let mut world = world_with(&["A"]);
    let changed = run(source, &mut world, 3).unwrap();
    let (id, a) = world.iter().next().unwrap();
    assert_eq!(a.local.position, [1.0, 3.0]);
    assert_eq!(changed, vec![id]);
}

#[test]
fn reading_leaves_nothing_changed() {
    let source = "function tick() local x, y = engine.position(engine.find('A')) end";
    let mut world = world_with(&["A"]);
    assert!(run(source, &mut world, 2).unwrap().is_empty());
}

#[test]
fn transforms_and_looks_are_read_and_set() {
    let source = "
        function tick()
            local a = engine.find('A')
            engine.set_rotation(a, 0.5)
            engine.set_scale(a, 1000)
            engine.set_flipped(a, not engine.flipped(a))
            engine.set_tint(a, 0.5, 2, -1)
            engine.set_piece(a, 'walk 2')
            local r, g, b, alpha = engine.tint(a)
            assert(r == 0.5 and g == 1 and b == 0 and alpha == 1)
            assert(engine.piece(a) == 'walk 2')
            assert(engine.scale(a) == 100)
            assert(engine.name(a) == 'A')
        end
    ";
    let mut world = world_with(&["A"]);
    run(source, &mut world, 1).unwrap();
    let (_, a) = world.iter().next().unwrap();
    assert_eq!(a.local.rotation, 0.5);
    assert!(a.local.flip_x);
    assert_eq!(a.look.as_ref().unwrap().tint, [0.5, 1.0, 0.0, 1.0]);
}

#[test]
fn families_are_seen() {
    let mut world = World::default();
    let parent = world.spawn("Parent", Transform::default());
    world.spawn_child(parent, "Child", Transform::default());
    let source = "
        function tick()
            local p = engine.find('Parent')
            local kids = engine.children(p)
            assert(#kids == 1)
            assert(engine.parent(kids[1]) == p)
            assert(engine.parent(p) == nil)
            assert(#engine.entities() == 2)
            assert(engine.find('Nobody') == nil)
        end
    ";
    run(source, &mut world, 1).unwrap();
}

#[test]
fn a_removed_entity_is_gone_even_when_its_slot_is_reused() {
    let mut world = world_with(&["A"]);
    let mut bridge = Bridge::new(
        "function tick() if not kept then kept = engine.find('A') end end",
        "test",
        1,
    )
    .unwrap();
    bridge.tick(&mut world, &Frame::default(), 1).unwrap();
    let a = world.iter().next().unwrap().0;
    world.despawn(a);
    world.spawn("B", Transform::default());
    let check = "assert(not engine.exists(kept)); assert(engine.name(kept) == nil)
                 engine.set_position(kept, 5, 5)";
    bridge
        .lua
        .globals()
        .set(
            "tick",
            bridge
                .lua
                .load(format!("return function() {check} end"))
                .eval::<Function>()
                .unwrap(),
        )
        .unwrap();
    let changed = bridge.tick(&mut world, &Frame::default(), 2).unwrap();
    assert!(changed.is_empty());
    assert_eq!(world.iter().next().unwrap().1.local.position, [0.0, 0.0]);
}

#[test]
fn nonsense_numbers_find_nothing() {
    let source = "
        function tick()
            for _, n in {-1, 0.5, 1e300, 0/0, 12345678} do
                assert(not engine.exists(n))
            end
        end
    ";
    run(source, &mut world_with(&["A"]), 1).unwrap();
}

#[test]
fn the_input_is_seen_through_actions() {
    let actions = Actions::default();
    let mut devices = Devices::default();
    devices.set("D", true);
    devices.set("Space", true);
    let frame = devices.sample(&actions);
    let mut bridge = Bridge::new(
        "function tick()
            local x, y = engine.axis('Move')
            assert(x == 1 and y == 0)
            assert(engine.pressed('Jump') and engine.held('Jump'))
            assert(not engine.released('Jump'))
            assert(not engine.held('No such action'))
        end",
        "test",
        1,
    )
    .unwrap();
    bridge.tick(&mut World::default(), &frame, 1).unwrap();
}

#[test]
fn the_clock_is_the_games() {
    let source = "
        function tick()
            assert(engine.tick() == 30)
            assert(engine.time() == 0.5)
            assert(engine.delta() == 1 / 60)
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge
        .tick(&mut World::default(), &Frame::default(), 30)
        .unwrap();
}

#[test]
fn the_clock_follows_the_game_s_ticks_a_second() {
    let source = "
        function tick()
            assert(engine.tick() == 30)
            assert(engine.time() == 1)
            assert(engine.delta() == 1 / 30)
        end
    ";
    let mut bridge = Bridge::new(source, "test", 1).unwrap();
    bridge.set_ticks_per_second(30);
    bridge
        .tick(&mut World::default(), &Frame::default(), 30)
        .unwrap();
    // Veer's `delta` is one tick too.
    let mut bridge = Bridge::veer(
        "module C { update { print(delta); } }\nC c: new C;\nend\n",
        "test.vr",
        1,
        &[],
    )
    .unwrap();
    bridge.set_ticks_per_second(20);
    bridge
        .tick(&mut World::default(), &Frame::default(), 1)
        .unwrap();
    assert_eq!(bridge.take_printed(), vec!["0.05"]);
}

#[test]
fn the_same_seed_runs_the_same() {
    let source = "
        function tick()
            for _, id in engine.entities() do
                engine.set_position(id, engine.random() * 10, engine.random_int(1, 6))
            end
        end
    ";
    let once = |seed| {
        let mut world = world_with(&["A", "B", "C"]);
        let mut bridge = Bridge::new(source, "test", seed).unwrap();
        for tick in 1..=10 {
            bridge.tick(&mut world, &Frame::default(), tick).unwrap();
        }
        world
            .iter()
            .map(|(_, e)| e.local.position)
            .collect::<Vec<_>>()
    };
    assert_eq!(once(42), once(42));
    assert_ne!(once(42), once(43));
}

#[test]
fn nothing_reaches_the_computer() {
    for line in [
        "local t = os.time()",
        "local r = math.random()",
        "math.randomseed(1)",
        "local n = collectgarbage('count')",
        "print('hi')",
        "require('x')",
        "io.write('x')",
    ] {
        let error = Bridge::new(line, "test", 1).unwrap_err();
        assert!(!error.0.is_empty(), "{line}");
    }
}

#[test]
fn the_engine_table_cant_be_changed() {
    assert!(Bridge::new("engine.random = function() return 4 end", "test", 1).is_err());
    assert!(Bridge::new("math.floor = nil", "test", 1).is_err());
}

#[test]
fn mistakes_say_where_they_are() {
    let error = Bridge::new("local x = ", "player", 1).unwrap_err();
    assert!(error.0.contains("player:1:"), "{error}");
    let mut world = world_with(&["A"]);
    let error = run(
        "function tick()\n engine.set_position('A', 1, 2)\nend",
        &mut world,
        1,
    )
    .unwrap_err();
    assert!(error.0.contains("test:2:"), "{error}");
    assert_eq!(world.len(), 1, "the world comes back after a mistake");
}

#[test]
fn a_loop_that_never_ends_is_stopped() {
    let mut world = world_with(&["A"]);
    let error = run("function tick() while true do end end", &mut world, 1).unwrap_err();
    assert!(error.0.contains("longer than a second"), "{error}");
    assert_eq!(world.len(), 1);
}

#[test]
fn numbers_that_aren_t_real_are_refused_by_the_call_s_name() {
    for (call, args) in [
        ("set_position", "a, 0/0, 0"),
        ("set_position", "a, 0, math.huge"),
        ("set_rotation", "a, 0/0"),
        ("set_scale", "a, -math.huge"),
        ("set_tint", "a, 1, 1, 0/0"),
        ("set_tint", "a, 1, 1, 1, 0/0"),
    ] {
        let mut world = world_with(&["A"]);
        let source =
            format!("function tick() local a = engine.find('A') engine.{call}({args}) end");
        let error = run(&source, &mut world, 1).unwrap_err();
        assert!(error.0.contains(call), "{call}({args}): {error}");
        let a = world.iter().next().unwrap().1;
        assert_eq!(a.local, Transform::at([0.0, 0.0]), "{call}({args})");
        assert_eq!(a.look.as_ref().unwrap().tint, Look::new("slime").tint);
        assert!(crate::level::read(&crate::level::write(&world)).is_ok());
    }
}

/// Runs Veer `source` for `ticks` ticks, giving what it printed.
fn run_veer(source: &str, seed: u64, ticks: u64) -> Result<Vec<String>, ScriptError> {
    let mut bridge = Bridge::veer(source, "test.vr", seed, &[])?;
    let mut world = World::default();
    for tick in 1..=ticks {
        bridge.tick(&mut world, &Frame::default(), tick)?;
    }
    Ok(bridge.take_printed())
}

#[test]
fn veer_runs_its_top_first_then_a_frame_each_tick() {
    let source = r#"
print("ready");
module Counter {
    has {
        int ticks: 0;
        float seconds: 0.0;
    }
    update {
        ticks +: 1;
        seconds +: delta;
        is ticks == 60? then {
            print("a second:", ticks, seconds);
        }
    }
}
end
"#;
    let printed = run_veer(source, 1, 60).unwrap();
    assert_eq!(printed.first().map(String::as_str), Some("ready"));
    let last = printed.last().unwrap();
    assert!(last.starts_with("a second: 60 1.0"), "{printed:?}");
}

#[test]
fn veer_timers_run_on_the_game_s_ticks() {
    let source = r#"
after 0.5 {
    print("half a second");
}
end
"#;
    assert!(run_veer(source, 1, 29).unwrap().is_empty());
    assert_eq!(run_veer(source, 1, 30).unwrap(), ["half a second"]);
}

#[test]
fn veer_s_random_numbers_are_the_engine_s_seeded_ones() {
    let source = r#"
print(Random.int(1, 1000000), Random.int(1, 1000000));
end
"#;
    let first = run_veer(source, 7, 0).unwrap();
    assert_eq!(
        first,
        run_veer(source, 7, 0).unwrap(),
        "the same seed, the same game"
    );
    assert_ne!(first, run_veer(source, 8, 0).unwrap(), "the seed is used");
}

#[test]
fn veer_mistakes_are_all_found_before_anything_runs() {
    let source = "print(\"never\");\nint x: \"words\";\nprint(y);\nend\n";
    let error = Bridge::veer(source, "test.vr", 1, &[]).unwrap_err();
    assert!(error.0.contains("test.vr, line 2"), "{error}");
    assert!(error.0.contains("test.vr, line 3"), "{error}");
}

#[test]
fn veer_that_quits_or_never_ends_is_stopped() {
    let quits = "after 0.1 {\n    quit;\n}\nend\n";
    let error = run_veer(quits, 1, 10).unwrap_err();
    assert!(error.0.contains("quit"), "{error}");
    let forever = "module Spin {\n    update {\n        loop {\n        }\n    }\n}\nend\n";
    let error = run_veer(forever, 1, 1).unwrap_err();
    assert!(error.0.contains("longer than a second"), "{error}");
}

/// The game's ready-made actions, by name.
fn action_names() -> Vec<String> {
    Actions::default().0.keys().cloned().collect()
}

#[test]
fn veer_code_moves_the_entity_it_is_put_on_with_the_game_s_input() {
    let source = r#"
import Input, Action from "game";

module Walker {
    init {
        print("on", entity, "at", entity.position);
    }
    update {
        entity.position +: Input.axis(Action.Move) * 6 * delta;
        is Input.isPressed(Action.Jump)? then {
            entity.turn +: 90;
            entity.size: 2;
            entity.mirrored: true;
        }
    }
}
end
"#;
    let mut world = world_with(&["Hero", "Other"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::veer(source, "walker.vr", 1, &action_names()).unwrap();
    bridge.put_on(hero, "Walker");
    let mut devices = Devices::default();
    devices.set("D", true);
    devices.set("Space", true);
    let actions = Actions::default();
    for tick in 1..=60 {
        let frame = devices.sample(&actions);
        let changed = bridge.tick(&mut world, &frame, tick).unwrap();
        assert_eq!(changed, vec![hero], "only its own entity changes");
    }
    let local = world.get(hero).unwrap().local;
    assert!((local.position[0] - 6.0).abs() < 1e-4, "{local:?}");
    assert!((local.rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(local.scale, 2.0);
    assert!(local.flip_x);
    assert_eq!(bridge.take_printed(), vec!["on Entity at [0.0, 0.0]"]);
}

#[test]
fn veer_s_library_holds_the_game_s_actions_and_misspelt_ones_are_mistakes() {
    let text = library(&action_names());
    assert!(
        text.contains("export state Action = [Jump, Move];"),
        "{text}"
    );
    assert!(library(&["Not a name".to_string()]).contains("export state Action = [NoActionsYet];"));
    let source = "import Input, Action from \"game\";\nbool b: Input.isHeld(Action.Jumpp);\nend\n";
    let error = Bridge::veer(source, "test.vr", 1, &action_names()).unwrap_err();
    assert!(
        error
            .0
            .contains("test.vr, line 2: `Action` has no option called `Jumpp`"),
        "{error}"
    );
}

#[test]
fn veer_s_one_of_a_kind_module_is_not_put_on_an_entity() {
    let mut world = world_with(&["Hero"]);
    let hero = world.iter().next().unwrap().0;
    let mut bridge = Bridge::veer(
        "module Score { has { int n: 0; } }\nend\n",
        "test.vr",
        1,
        &[],
    )
    .unwrap();
    bridge.put_on(hero, "Score");
    let error = bridge.tick(&mut world, &Frame::default(), 1).unwrap_err();
    assert!(error.0.contains("`Score` is one of a kind"), "{error}");
}

#[test]
fn actions_veer_can_t_use_are_left_out_and_said_so_and_input_is_always_there() {
    for words in [
        &["end", "Jump"][..],
        &["is"],
        &["wait", "Move"],
        &["Not a name"],
        &[],
    ] {
        let actions: Vec<String> = words.iter().map(|w| w.to_string()).collect();
        let source = "import Input, Action from \"game\";\nprint(\"ready\");\nend\n";
        let mut bridge = Bridge::veer(source, "test.vr", 1, &actions)
            .unwrap_or_else(|e| panic!("{actions:?}: {e}"));
        let printed = bridge.take_printed();
        assert_eq!(
            printed.last().map(String::as_str),
            Some("ready"),
            "{actions:?}"
        );
        for word in words.iter().filter(|w| !usable_action(w)) {
            assert!(
                printed
                    .iter()
                    .any(|line| line.contains(&format!("`{word}` is left out"))),
                "{actions:?}: {printed:?}"
            );
        }
    }
    assert!(usable_action("Jump") && usable_action("move_left"));
    assert!(!usable_action("end") && !usable_action("2Jump") && !usable_action(""));
}

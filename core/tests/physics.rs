use tow_core::*;

const RIGHT: Input = Input { stick: v(1.0, 0.0), hook: false, haul: false, slack: false };
const LEFT: Input = Input { stick: v(-1.0, 0.0), ..RIGHT };
const HOOK: Input = Input { stick: v(0.0, 0.0), hook: true, haul: false, slack: false };

/// Open water: a game with the tug and load put where the test wants them
fn lone(tug: V, tonnes: f64) -> Game {
    let mut g = Game::new(0, 1);
    g.walls.clear();
    g.tugs[0].body.pos = tug;
    g.tugs[0].body.place();
    let k = g.loads[0].mass / (tonnes * 1000.0);
    g.loads[0].body.inv_mass *= k;
    g.loads[0].body.inv_inertia *= k;
    g.loads[0].draught /= k;
    g.loads[0].mass /= k;
    g
}

#[test]
fn a_free_tug_reaches_its_real_speed() {
    let mut g = lone(v(20.0, 20.0), 300.0);
    for _ in 0..30 * 40 {
        g.step(&[RIGHT]);
    }
    let knots = g.tugs[0].body.vel.x / 0.5144;
    println!("free speed {knots:.1} knots");
    assert!((9.0..10.2).contains(&knots));
}

#[test]
fn a_heavy_load_starts_slowly_and_runs_on() {
    let mut g = lone(v(90.0, 72.0), 320.0);
    g.step(&[HOOK]);
    assert!(g.tugs[0].rope.is_some());
    let mut at = vec![];
    for i in 0..30 * 40 {
        g.step(&[RIGHT]);
        if i % 150 == 149 {
            at.push(g.loads[0].body.vel.len());
        }
    }
    println!("one tug, 320 t: speed each 5 s {at:.2?}, rope {:.0} kN", g.tugs[0].rope.as_ref().unwrap().tension / 1000.0);
    assert!(at[1] < 2.6, "it should feel heavy");
    let (v0, x0) = (g.loads[0].body.vel.len(), g.loads[0].body.pos.x);
    g.tugs[0].rope = None;
    let mut t = 0.0;
    while g.loads[0].body.vel.len() > 0.25 && t < 200.0 {
        g.step(&[Input::default()]);
        t += TICK;
    }
    println!("let go at {v0:.2} m/s: runs on {:.0} m in {t:.0} s", g.loads[0].body.pos.x - x0);
    assert!(g.loads[0].body.pos.x - x0 > 40.0);
}

/// A tug drifting at `speed` comes to the end of its slack rope, engine off
fn breaks_at(length: f64, speed: f64) -> bool {
    let mut g = lone(v(90.0, 72.0), 320.0);
    g.step(&[HOOK]);
    let y = g.loads[0].body.at(g.loads[0].bollards[0]).y;
    g.tugs[0].body.pos = v(80.0 + length * 0.97 + 1.0, y);
    g.tugs[0].body.vel = v(speed, 0.0);
    g.tugs[0].body.place();
    let hook = g.hook_point(0);
    g.tugs[0].rope = Some(Rope::new(0, 0, length, hook, v(80.0, y)));
    for _ in 0..30 * 8 {
        g.step(&[Input::default()]);
        if g.tugs[0].snaps > 0 {
            return true;
        }
    }
    false
}

#[test]
fn short_ropes_break_and_long_ones_forgive() {
    let limit = |length| (1..40).map(|i| i as f64 * 0.25).find(|s| breaks_at(length, *s));
    let (short, long) = (limit(12.0), limit(40.0));
    println!("12 m rope breaks from a jerk of {short:?} m/s, 40 m from {long:?} m/s");
    assert!(short.is_some());
    assert!(long.map_or(true, |l| l > short.unwrap()));
}

#[test]
fn a_steady_pull_never_breaks_it_and_stretch_is_right() {
    let mut g = lone(v(90.0, 72.0), 5000.0);
    g.step(&[HOOK]);
    for _ in 0..30 * 30 {
        g.step(&[RIGHT]);
    }
    let r = g.tugs[0].rope.as_ref().unwrap();
    println!("steady pull {:.0} kN = {:.0}% of breaking", r.tension / 1000.0, r.tension / ROPE_STRENGTH * 100.0);
    assert!((60_000.0..100_000.0).contains(&r.tension));
}

#[test]
fn a_rope_goes_round_a_quay_not_through_it() {
    let mut g = lone(v(90.0, 70.0), 300.0);
    g.step(&[HOOK]);
    g.tugs[0].rope.as_mut().unwrap().length = 45.0;
    let mut w = Body::new(v(105.0, 90.0), 0.0, vec![v(-4.0, -12.0), v(4.0, -12.0), v(4.0, 12.0), v(-4.0, 12.0)], 0.0, 0.0);
    w.place();
    g.walls.push(w);
    let mut worst = 0.0f64;
    for i in 0..30 * 40 {
        let to = if i < 240 { v(1.0, 0.0) } else { v(-0.3, 1.0) };
        g.step(&[Input { stick: to, ..RIGHT }]);
        if let Some(r) = &g.tugs[0].rope {
            for n in &r.nodes {
                let d = *n - v(105.0, 90.0);
                worst = worst.max((4.0 - d.x.abs()).min(12.0 - d.y.abs()));
            }
        }
        for b in g.tugs.iter().map(|t| &t.body).chain(g.loads.iter().map(|l| &l.body)) {
            assert!(b.pos.x.is_finite() && b.vel.len() < 12.0, "blew up at {i}");
        }
    }
    println!("deepest a rope got into the quay: {worst:.2} m");
    assert!(worst < 0.3);
}

#[test]
fn the_same_inputs_give_the_same_bits() {
    let play = || {
        let mut g = Game::new(3, 4);
        for i in 0..3000u32 {
            let s = |k: u32| V::of_angle(((i / 40 + k) * 37 % 63) as f64 * 0.1);
            let ins: Vec<Input> = (0..4).map(|k| Input { stick: s(k), hook: (i + k * 9) % 90 == 0, haul: i % 5 == 0, slack: i % 7 == 0 }).collect();
            g.step(&ins);
        }
        g.hash()
    };
    assert_eq!(play(), play());
}

#[test]
fn full_reverse_stops_a_load_only_from_behind() {
    // The tug ahead cannot stop what it pulls: a rope does not push
    let mut g = lone(v(90.0, 72.0), 320.0);
    g.step(&[HOOK]);
    for _ in 0..30 * 15 {
        g.step(&[RIGHT]);
    }
    let v0 = g.loads[0].body.vel.x;
    for _ in 0..30 * 2 {
        g.step(&[LEFT]);
    }
    assert!(g.loads[0].body.vel.x > v0 * 0.7);
}

#[test]
fn nothing_touches_at_the_start_and_berths_are_clear() {
    for level in 0..LEVELS {
        let g = Game::new(level, 4);
        let all: Vec<&Body> = g.tugs.iter().map(|t| &t.body).chain(g.loads.iter().map(|l| &l.body)).chain(g.walls.iter()).collect();
        let moving = g.tugs.len() + g.loads.len();
        for i in 0..moving {
            for k in i + 1..all.len() {
                assert!(overlap(&all[i].world, &all[k].world).is_none(), "level {level}: {i} touches {k}");
            }
        }
        for l in &g.loads {
            let there = Body::new(l.berth.pos, l.berth.angle, l.body.shape.clone(), 0.0, 0.0);
            assert!(g.walls.iter().all(|w| overlap(&w.world, &there.world).is_none()), "level {level}: berth blocked");
        }
    }
}

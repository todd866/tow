//! The game for a web page: plain numbers in, plain numbers out.
use std::cell::RefCell;
use tow_core::*;

struct State {
    game: Game,
    inputs: [Input; 4],
    out: Vec<f32>,
}
thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}
fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(s.borrow_mut().get_or_insert_with(|| State { game: Game::new(0, 2), inputs: [Input::default(); 4], out: vec![] })))
}

#[no_mangle]
pub extern "C" fn start(level: usize, tugs: usize) {
    with(|s| {
        s.game = Game::new(level.min(LEVELS - 1), tugs.clamp(1, 4));
        s.inputs = [Input::default(); 4];
    })
}
/// buttons: 1 hook, 2 haul in, 4 let out
#[no_mangle]
pub extern "C" fn input(tug: usize, x: f64, y: f64, buttons: u32) {
    with(|s| {
        if let Some(i) = s.inputs.get_mut(tug) {
            *i = Input { stick: v(x, y), hook: buttons & 1 != 0, haul: buttons & 2 != 0, slack: buttons & 4 != 0 };
        }
    })
}
#[no_mangle]
pub extern "C" fn step() {
    with(|s| s.game.step(&s.inputs))
}
#[no_mangle]
pub extern "C" fn hash_low() -> u32 {
    with(|s| s.game.hash() as u32)
}
/// Writes the picture; `picture_len` numbers from the address returned
#[no_mangle]
pub extern "C" fn picture() -> *const f32 {
    with(|s| {
        let g = &s.game;
        let o = &mut s.out;
        o.clear();
        let mut add = |xs: &[f64]| o.extend(xs.iter().map(|x| *x as f32));
        let won = match g.outcome {
            Outcome::Playing => 0.0,
            Outcome::Won => 1.0,
            Outcome::Lost => 2.0,
        };
        add(&[g.time, won, g.level.par, g.level.current.x, g.level.current.y, g.level.current_x.0, g.level.current_x.1]);
        add(&[g.tugs.len() as f64, g.loads.len() as f64, g.level.quays.len() as f64, g.ferry.is_some() as u8 as f64, g.events.len() as f64]);
        for (i, t) in g.tugs.iter().enumerate() {
            let hook = g.hook_point(i);
            add(&[t.body.pos.x, t.body.pos.y, t.body.angle, t.thrust.x, t.thrust.y, t.waiting / RATE, t.snaps as f64]);
            let near = if t.rope.is_none() && t.waiting <= 0.0 { g.nearest_bollard(i) } else { None };
            let at = near.map(|(l, b, _)| g.loads[l].body.at(g.loads[l].bollards[b]));
            add(&[at.is_some() as u8 as f64, at.map_or(0.0, |p| p.x), at.map_or(0.0, |p| p.y)]);
            add(&[t.rope.is_some() as u8 as f64]);
            if let Some(r) = &t.rope {
                let end = g.loads[r.load].body.at(g.loads[r.load].bollards[r.bollard]);
                add(&[r.length, r.tension / ROPE_STRENGTH, hook.x, hook.y]);
                for n in &r.nodes {
                    add(&[n.x, n.y]);
                }
                add(&[end.x, end.y]);
            }
        }
        for l in &g.loads {
            add(&[l.body.pos.x, l.body.pos.y, l.body.angle, l.length, l.width, l.damage, l.body.vel.x, l.body.vel.y]);
            add(&[l.berth.pos.x, l.berth.pos.y, l.berth.angle, l.held, l.done as u8 as f64]);
        }
        for (c, size) in &g.level.quays {
            add(&[c.x, c.y, size.x, size.y]);
        }
        if let Some(f) = &g.ferry {
            add(&[f.pos.x, f.pos.y, f.angle]);
        }
        for e in &g.events {
            let (kind, who, much) = match *e {
                Event::Hooked(i) => (0, i, 0.0),
                Event::LetGo(i) => (1, i, 0.0),
                Event::Snapped(i) => (2, i, 0.0),
                Event::Hit(i, s) => (3, i, s),
                Event::Berthed(i) => (4, i, 0.0),
            };
            add(&[kind as f64, who as f64, much]);
        }
        o.as_ptr()
    })
}
#[no_mangle]
pub extern "C" fn picture_len() -> usize {
    with(|s| s.out.len())
}

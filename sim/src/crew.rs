//! Scripted players. Each looks after one tug, sees the world a little late, and
//! knows only what a person on the sofa could: where the load should go, and
//! which end is theirs.
use tow_core::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skill {
    /// Everyone pulls at the berth, flat out, and brakes when it is close
    Careless,
    /// Thinks ahead, but late, roughly, and not far enough
    Fair,
    /// Thinks ahead in good time
    Good,
    /// No ropes: everyone shoves the load from behind, and from ahead to stop it
    Push,
}

struct Mate {
    load: usize,
    bollard: usize,
    /// Which way to pull now, and how hard
    pull: V,
    hard: f64,
    think_at: f64,
    aim_off: f64,
    pressed: bool,
}

pub struct Crew {
    skill: Skill,
    mates: Vec<Mate>,
    route: Vec<Vec<(V, Option<f64>)>>,
    leg: Vec<usize>,
    past: Vec<Vec<(V, V, f64, f64)>>,
    rng: u64,
    /// How well they match the load's speed before the rope comes tight
    touch: f64,
}

fn turn(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    a - t * ((a + t / 2.0) / t).floor()
}

/// The way a person would say it should go
fn route(level: usize, load: usize, g: &Game) -> Vec<(V, Option<f64>)> {
    let end = g.loads[load].berth;
    let mut r = match level {
        1 => vec![(v(140.0, 104.0), None), (v(189.0, 104.0), Some(end.angle))],
        2 => vec![(v(120.0, 64.0), Some(0.0)), (v(185.0, 73.0), Some(0.0))],
        3 => vec![(v(108.0, 80.0), None), (v(165.0, 60.0), None)],
        4 => vec![(v(120.0, end.pos.y), Some(0.0)), (v(180.0, end.pos.y), Some(0.0))],
        _ => vec![],
    };
    r.push((end.pos, Some(end.angle)));
    r
}

impl Crew {
    pub fn new(g: &Game, skill: Skill, seed: u64) -> Crew {
        let n = g.tugs.len();
        let two = g.loads.len() == 2;
        let mates = (0..n)
            .map(|i| {
                // One end each; with four, a corner each
                let bollard = match (n, i) {
                    _ if two => [0, 1, 3, 2][i],
                    (1, _) => 0,
                    (2, _) => [0, 3][i],
                    (3, _) => [0, 1, 2][i],
                    _ => [0, 1, 2, 3][i],
                };
                Mate { load: if two { i % 2 } else { 0 }, bollard, pull: v(0.0, 0.0), hard: 0.0, think_at: 0.0, aim_off: 0.0, pressed: false }
            })
            .collect();
        let level = (0..LEVELS).find(|i| tow_core::level(*i).name == g.level.name).unwrap();
        Crew {
            skill,
            mates,
            route: (0..g.loads.len()).map(|l| route(level, l, g)).collect(),
            leg: vec![0; g.loads.len()],
            past: vec![],
            rng: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1,
            touch: match skill {
                Skill::Careless => 0.12,
                Skill::Fair => 0.3,
                Skill::Good | Skill::Push => 0.5,
            },
        }
    }

    fn chance(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    pub fn think(&mut self, g: &Game) -> Vec<Input> {
        let (late, every, rough, foresight) = match self.skill {
            Skill::Careless => (0.35, 0.6, 0.35, 0.0),
            Skill::Fair => (0.35, 0.5, 0.25, 0.5),
            Skill::Good | Skill::Push => (0.25, 0.25, 0.1, 1.0),
        };
        self.past.push(g.loads.iter().map(|l| (l.body.pos, l.body.vel, l.body.angle, l.body.spin)).collect());
        let keep = (late / FRAME) as usize;
        if self.past.len() > keep + 1 {
            self.past.remove(0);
        }
        let seen = self.past[0].clone();
        for l in 0..g.loads.len() {
            let last = self.route[l].len() - 1;
            if self.leg[l] < last {
                let (p, a) = self.route[l][self.leg[l]];
                let straight = a.map_or(true, |a| (turn((seen[l].2 - a) * 2.0) / 2.0).abs() < 0.35);
                if (seen[l].0 - p).len() < 14.0 && straight {
                    self.leg[l] += 1;
                }
            }
        }
        // With one load berthed, everyone goes to the other
        for i in 0..self.mates.len() {
            if g.loads[self.mates[i].load].done {
                if let Some(other) = g.loads.iter().position(|l| !l.done) {
                    let taken: Vec<usize> = self.mates.iter().filter(|m| m.load == other).map(|m| m.bollard).collect();
                    let free = [0, 3, 1, 2].into_iter().find(|b| !taken.contains(b)).unwrap_or(0);
                    self.mates[i].load = other;
                    self.mates[i].bollard = free;
                }
            }
        }
        (0..g.tugs.len()).map(|i| self.steer(g, i, &seen, every, rough, foresight)).collect()
    }

    fn steer(&mut self, g: &Game, i: usize, seen: &[(V, V, f64, f64)], every: f64, rough: f64, foresight: f64) -> Input {
        let (l, b) = (self.mates[i].load, self.mates[i].bollard);
        let load = &g.loads[l];
        let me = g.hook_point(i);
        let local = load.bollards[b];
        let end = load.body.at(local);
        let outward = (load.body.at(v(local.x * 1.3, local.y * 2.2)) - end).unit();
        if self.skill == Skill::Push {
            return Input { stick: self.shove(g, i, seen), ..Input::default() };
        }
        let Some(rope) = &g.tugs[i].rope else {
            let to = end + outward * 7.0;
            let close = (me - end).len() < REACH - 1.5 && !g.tugs[i].rope.is_some();
            let ready = close && g.nearest_bollard(i).map(|n| (n.0, n.1)) == Some((l, b));
            let press = ready && !self.mates[i].pressed;
            self.mates[i].pressed = press;
            return Input { stick: self.go(g, i, to, load), hook: press, ..Input::default() };
        };
        if rope.load != l {
            let press = !self.mates[i].pressed;
            self.mates[i].pressed = press;
            return Input { hook: press, ..Input::default() };
        }
        self.mates[i].pressed = false;

        if g.time >= self.mates[i].think_at {
            let (c, _) = (self.chance(), ());
            self.mates[i].think_at = g.time + every * (1.0 + 0.4 * c);
            self.mates[i].aim_off = rough * self.chance();
            let (pos, vel, angle, spin) = seen[l];
            let (to, want_angle) = self.route[l][self.leg[l]];
            let last = self.leg[l] + 1 == self.route[l].len();
            let way = to - pos;
            let d = way.len();
            let to_it = way.unit();
            let arm = load.body.dir * local.x + load.body.dir.perp() * local.y;
            let along = vel.dot(to_it);
            let mut u;
            if self.skill == Skill::Careless {
                let brake = last && d < 22.0 && along > 0.4;
                u = if brake { -to_it } else { to_it };
            } else {
                // Slow down in time to stop; a good crew believes how long that takes
                let slowing = 0.09 * (2.0 - foresight);
                let mut speed = (2.0 * slowing * (d - 0.5).max(0.0)).sqrt().min(2.6);
                if !last {
                    speed = speed.max(1.5);
                }
                if self.must_wait(g, pos) {
                    speed = 0.0;
                }
                let more = speed - along;
                // The front pulls, the back holds; lying across the way, both pull
                let axis = load.body.dir * local.x.signum();
                let front = axis.dot(to_it) > 0.45;
                let back = axis.dot(to_it) < -0.45;
                let go = if back { (more / 0.4).clamp(-1.0, 0.0) } else if front { (more / 0.4).clamp(0.0, 1.0) } else { (more / 0.4).clamp(-1.0, 1.0) };
                // Lie along the way until near the berth, then as the berth lies
                let across = !last || d > 40.0;
                let heading = if across { way.angle() } else { want_angle.unwrap_or(way.angle()) };
                let heading = if last || want_angle.is_none() { heading } else { want_angle.unwrap() };
                let turn_by = turn((heading - angle) * 2.0) / 2.0;
                let rate = (turn_by * 0.3).clamp(-0.1, 0.1) - spin;
                let swing = if rate.abs() < 0.008 { v(0.0, 0.0) } else { arm.perp().unit() * (rate * 9.0).clamp(-0.8, 0.8) };
                let drift = vel - to_it * along + g.water_at(pos) * 0.5;
                u = to_it * go + swing - drift * 0.8;
            }
            // Each keeps to their own end, and leans to one side or the other:
            // driving round to pull the opposite way takes longer than it saves
            let own_end = load.body.dir * local.x.signum();
            let lean = turn(u.angle() - own_end.angle());
            if self.skill != Skill::Careless {
                u = if lean.abs() > 2.0 { v(0.0, 0.0) } else { V::of_angle(own_end.angle() + lean.clamp(-1.1, 1.1)) * u.len() };
            }
            let hard = u.len().min(1.0);
            if hard > 0.2 {
                self.mates[i].pull = u.unit();
                self.mates[i].hard = hard;
            } else {
                self.mates[i].hard = 0.0;
                if self.mates[i].pull.len() == 0.0 || self.mates[i].pull.dot(own_end) < 0.3 {
                    self.mates[i].pull = own_end;
                }
            }
        }
        let m = &self.mates[i];
        let pull = V::of_angle(m.pull.angle() + m.aim_off);
        let now = me - end;
        // Swing round at the end of the rope, a bit at a time, never across the load
        let off = turn(pull.angle() - now.angle());
        let toward = V::of_angle(now.angle() + off.clamp(-0.7, 0.7));
        let along = now.dot(toward);
        let beside = toward * along - now;
        let closing = g.tugs[i].body.vel_at(me) - load.body.vel_at(end);
        let sideways = closing - toward * closing.dot(toward);
        let ready = 1.0 - (off.abs() / 0.8).min(1.0);
        // Take up the slack gently, then lean on it
        let slack = rope.length * if m.hard > 0.0 { 1.02 } else { 0.92 } - along;
        let ease = (slack.clamp(-4.0, 4.0) * 0.25 - closing.dot(toward)) * self.touch;
        let push = if slack < 0.5 && m.hard > 0.0 { (m.hard * ready).max(ease) } else { ease };
        if self.skill == Skill::Careless {
            // Straight at it, wherever their rope is made fast
            return Input { stick: pull, slack: rope.length < 19.0, ..Input::default() };
        }
        let mut stick = toward * push + beside * 0.16 - sideways * 0.22 + load.body.vel * 0.08;
        if stick.len() > 1.0 {
            stick = stick.unit();
        }
        // A longer rope is kinder; a shorter one fits the berth
        let near_end = self.leg[l] + 1 == self.route[l].len() && (load.body.pos - load.berth.pos).len() < 30.0;
        let good = if near_end { 14.0 } else { 20.0 };
        Input { stick, hook: false, haul: rope.length > good + 1.0, slack: rope.length < good - 1.0 }
    }

    /// Is the ferry about to cross in front of the load?
    fn must_wait(&self, g: &Game, pos: V) -> bool {
        let Some(f) = &g.ferry else { return false };
        let ahead = f.pos.x - pos.x;
        if !(20.0..55.0).contains(&ahead) {
            return false;
        }
        if f.vel.len() == 0.0 {
            // Tied up; it may leave before we are across
            let spec = g.level.ferry.as_ref().unwrap();
            let t = g.time * RATE - spec.first;
            let next = if t < 0.0 { -t } else { spec.every - t % spec.every };
            return next < 14.0;
        }
        (f.pos.y - pos.y) * f.vel.y < 25.0 * f.vel.y.abs()
    }

    /// Pushing: get behind the load as seen from where it should go, and shove
    fn shove(&self, g: &Game, i: usize, seen: &[(V, V, f64, f64)]) -> V {
        let l = self.mates[i].load;
        let load = &g.loads[l];
        let (pos, vel, angle, spin) = seen[l];
        let (to, want_angle) = self.route[l][self.leg[l]];
        let way = to - pos;
        let speed = (0.18 * way.len()).sqrt().min(2.6);
        let speed = if self.must_wait(g, pos) { 0.0 } else { speed };
        let need = way.unit() * speed - vel;
        let u = if need.len() > 0.15 { need.unit() } else { way.unit() };
        // Spread along the side that faces away, more to the end that should gain
        let n = g.tugs.len() as f64;
        let side = u.perp();
        let across = (load.body.dir.dot(side).abs() * load.length + load.body.dir.perp().dot(side).abs() * load.width) * 0.38;
        let heading = if way.len() > 40.0 { way.angle() } else { want_angle.unwrap_or(way.angle()) };
        let turn_by = turn((heading - angle) * 2.0) / 2.0;
        let lean = ((turn_by * 0.3).clamp(-0.1, 0.1) - spin) * -14.0;
        let place = if n > 1.0 { (i as f64 / (n - 1.0)) * 2.0 - 1.0 } else { 0.0 };
        let offset = side * ((place * 0.7 + lean.clamp(-0.6, 0.6)).clamp(-1.0, 1.0) * across);
        let back = (load.body.dir.dot(u).abs() * load.length + load.body.dir.perp().dot(u).abs() * load.width) * 0.5;
        let me = g.tugs[i].body.pos;
        let spot = pos + offset - u * (back + TUG_LENGTH * 0.45);
        if (me - spot).len() < 7.0 && (me - pos).dot(u) < 0.0 {
            (u * need.len().min(1.0).max(0.1) + (spot - me) * 0.1).unit() * need.len().clamp(0.15, 1.0)
        } else {
            self.go(g, i, spot, load)
        }
    }

    /// Drive somewhere without running into things
    fn go(&self, g: &Game, i: usize, to: V, load: &Load) -> V {
        let me = g.tugs[i].body.pos;
        let mut d = (to - me).unit() * ((to - me).len() * 0.07).min(1.0);
        let mut dodge = |p: V, size: f64| {
            let away = me - p;
            let gap = away.len() - size;
            if gap < 12.0 {
                let u = away.unit();
                let side = if u.perp().dot(to - me) >= 0.0 { u.perp() } else { -u.perp() };
                d += (u * 0.6 + side * 0.9) * ((12.0 - gap) / 12.0).clamp(0.0, 1.5);
            }
        };
        for k in [-0.38, -0.13, 0.13, 0.38] {
            dodge(load.body.pos + load.body.dir * (load.length * k), load.width * 0.5 + 5.0);
        }
        for (k, t) in g.tugs.iter().enumerate() {
            if k != i {
                dodge(t.body.pos, 3.0);
            }
        }
        if let Some(f) = &g.ferry {
            dodge(f.pos + f.vel * 4.0, 12.0);
        }
        d - (g.tugs[i].body.vel - load.body.vel) * 0.06
    }
}

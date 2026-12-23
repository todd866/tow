use crate::geom::*;
use crate::level::*;
use crate::rope::*;

/// One picture, in the players' seconds
pub const FRAME: f64 = 1.0 / 60.0;
/// The harbour runs at twice real speed. Every mass and force is real, but real
/// towing is slow to watch.
pub const RATE: f64 = 2.0;
/// One picture, in the harbour's seconds
pub const TICK: f64 = FRAME * RATE;
const STEPS: usize = 20;
const DT: f64 = TICK / STEPS as f64;

// The tug is a Damen Stan Tug 1205: 13.1 m by 5.3 m, 55 t, 9 t bollard pull,
// about 9.7 knots.
pub const TUG_LENGTH: f64 = 13.1;
pub const TUG_BEAM: f64 = 5.3;
pub const TUG_MASS: f64 = 55_000.0;
pub const TUG_PULL: f64 = 88_000.0;
const TUG_SPEED: f64 = 5.0;
/// A propeller pulls less as the boat speeds up: this share is gone at full speed
const PULL_LOST: f64 = 0.5;
/// Where the rope is made fast, forward of the middle
const HOOK: V = v(-1.0, 0.0);

/// Nylon of about 42 mm (a maker gives 450 kN for 48 mm): four times what one
/// tug can pull steadily, so only a jerk breaks it
pub const ROPE_STRENGTH: f64 = 350_000.0;
pub const ROPE_MIN: f64 = 10.0;
pub const ROPE_MAX: f64 = 50.0;
const WINCH: f64 = 2.0;
/// The winch cannot haul in against more than this
const WINCH_PULL: f64 = 60_000.0;
pub const REACH: f64 = 13.0;
const NEW_ROPE: f64 = 6.0;

const WATER_DENSITY: f64 = 1000.0;
/// Hoerner's figure for a square barge, slow
const BLUFF: f64 = 0.9;
/// Slower than this, near enough and straight enough, the men ashore get lines
/// on it and pull it in. Parking to the inch is not the game.
const CATCH: f64 = 0.7;
/// Speed of a nudge a tug's fenders take up
const FENDER: f64 = 1.8;
const NEAR: f64 = 8.0;
const STRAIGHT: f64 = 0.45;
/// Players' seconds from the first line to made fast
const HOLD: f64 = 1.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// -1 to 1 each way; y is down the screen
    pub stick: V,
    /// Make fast to the nearest bollard, or let go
    pub hook: bool,
    pub haul: bool,
    pub slack: bool,
}

#[derive(Clone, Debug)]
pub struct Tug {
    pub body: Body,
    pub rope: Option<Rope>,
    pub thrust: V,
    /// Seconds until there is a new rope
    pub waiting: f64,
    pub snaps: u32,
    held: bool,
}

#[derive(Clone, Debug)]
pub struct Load {
    pub body: Body,
    pub mass: f64,
    pub draught: f64,
    pub length: f64,
    pub width: f64,
    pub bollards: [V; 6],
    /// 0 whole, 1 lost
    pub damage: f64,
    pub berth: Spot,
    /// Seconds it has lain still in its berth
    pub held: f64,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Hooked(usize),
    LetGo(usize),
    Snapped(usize),
    /// Load, and speed of the blow in m/s
    Hit(usize, f64),
    Berthed(usize),
}

#[derive(Clone)]
pub struct Game {
    pub level: Level,
    pub tugs: Vec<Tug>,
    pub loads: Vec<Load>,
    pub walls: Vec<Body>,
    pub ferry: Option<Body>,
    pub time: f64,
    pub outcome: Outcome,
    /// What happened in the last frame
    pub events: Vec<Event>,
}

fn box_inertia(m: f64, l: f64, w: f64) -> f64 {
    m * (l * l + w * w) / 12.0
}

impl Game {
    pub fn new(number: usize, players: usize) -> Game {
        let level = level(number);
        let (l, b) = (TUG_LENGTH / 2.0, TUG_BEAM / 2.0);
        let hull = vec![v(-l, -b * 0.8), v(l * 0.45, -b), v(l, 0.0), v(l * 0.45, b), v(-l, b * 0.8)];
        let tugs = (0..players)
            .map(|i| Tug {
                body: Body::new(level.tugs[i], 0.0, hull.clone(), TUG_MASS * 1.1, box_inertia(TUG_MASS * 1.3, TUG_LENGTH, TUG_BEAM)),
                rope: None,
                thrust: v(0.0, 0.0),
                waiting: 0.0,
                snaps: 0,
                held: false,
            })
            .collect();
        let loads = level
            .loads
            .iter()
            .map(|s| {
                let mass = s.tonnes_each * 1000.0 * players as f64;
                let draught = mass / (WATER_DENSITY * s.length * s.width);
                let (x, y) = (s.length / 2.0, s.width / 2.0);
                Load {
                    // Water that has to move with it: little end on, much broadside.
                    // A quarter is between the two.
                    body: Body::new(s.start.pos, s.start.angle, box_shape(s.length, s.width), mass * 1.25, box_inertia(mass * 1.5, s.length, s.width)),
                    mass,
                    draught,
                    length: s.length,
                    width: s.width,
                    bollards: [v(x, -y), v(x, y), v(-x, -y), v(-x, y), v(0.0, -y), v(0.0, y)],
                    damage: 0.0,
                    berth: s.berth,
                    held: 0.0,
                    done: false,
                }
            })
            .collect();
        let wall = |c: V, s: V| Body::new(c, 0.0, box_shape(s.x, s.y), 0.0, 0.0);
        let mut walls: Vec<Body> = level.quays.iter().map(|(c, s)| wall(*c, *s)).collect();
        let (w, h, t) = (WATER.x, WATER.y, 20.0);
        walls.push(wall(v(w / 2.0, -t / 2.0), v(w + 2.0 * t, t)));
        walls.push(wall(v(w / 2.0, h + t / 2.0), v(w + 2.0 * t, t)));
        walls.push(wall(v(-t / 2.0, h / 2.0), v(t, h)));
        walls.push(wall(v(w + t / 2.0, h / 2.0), v(t, h)));
        let ferry = level.ferry.as_ref().map(|f| Body::new(f.from, (f.to - f.from).angle(), box_shape(30.0, 10.0), 0.0, 0.0));
        Game { level, tugs, loads, walls, ferry, time: 0.0, outcome: Outcome::Playing, events: vec![] }
    }

    pub fn water_at(&self, p: V) -> V {
        let (a, b) = self.level.current_x;
        if p.x >= a && p.x <= b {
            self.level.current
        } else {
            v(0.0, 0.0)
        }
    }

    pub fn hook_point(&self, tug: usize) -> V {
        self.tugs[tug].body.at(HOOK)
    }

    /// The bollard a tug would make fast to now
    pub fn nearest_bollard(&self, tug: usize) -> Option<(usize, usize, f64)> {
        let p = self.hook_point(tug);
        let mut best: Option<(usize, usize, f64)> = None;
        for (l, load) in self.loads.iter().enumerate().filter(|(_, l)| !l.done) {
            for (b, at) in load.bollards.iter().enumerate() {
                let d = (load.body.at(*at) - p).len();
                if d < REACH && best.map_or(true, |x| d < x.2) {
                    best = Some((l, b, d));
                }
            }
        }
        best
    }

    /// One picture's worth: a sixtieth of a second
    pub fn step(&mut self, inputs: &[Input]) {
        self.events.clear();
        for i in 0..self.tugs.len() {
            let input = inputs.get(i).copied().unwrap_or_default();
            self.crew(i, input);
        }
        for _ in 0..STEPS {
            self.move_ferry();
            self.small_step();
            self.time += DT / RATE;
        }
        if self.outcome == Outcome::Playing {
            self.judge();
        }
    }

    fn crew(&mut self, i: usize, input: Input) {
        let pressed = input.hook && !self.tugs[i].held;
        self.tugs[i].held = input.hook;
        if pressed {
            if self.tugs[i].rope.is_some() {
                self.tugs[i].rope = None;
                self.events.push(Event::LetGo(i));
            } else if self.tugs[i].waiting <= 0.0 {
                if let Some((l, b, d)) = self.nearest_bollard(i) {
                    let to = self.loads[l].body.at(self.loads[l].bollards[b]);
                    let length = (d + 1.0).max(ROPE_MIN);
                    self.tugs[i].rope = Some(Rope::new(l, b, length, self.hook_point(i), to));
                    self.events.push(Event::Hooked(i));
                }
            }
        }
        let t = &mut self.tugs[i];
        t.waiting = (t.waiting - TICK).max(0.0);
        if let Some(r) = &mut t.rope {
            if input.haul && r.tension < WINCH_PULL {
                r.length = (r.length - WINCH * TICK).max(ROPE_MIN);
            }
            if input.slack {
                r.length = (r.length + WINCH * TICK).min(ROPE_MAX);
            }
        }
        let l = input.stick.len();
        let want = if l > 1.0 { input.stick * (1.0 / l) } else { input.stick };
        // The engine and the steering take about a third of a second to answer
        t.thrust += (want - t.thrust) * (TICK / 0.3);
    }

    fn move_ferry(&mut self) {
        if let (Some(b), Some(f)) = (&mut self.ferry, &self.level.ferry) {
            let since = self.time * RATE - f.first;
            let trip = (since / f.every).floor();
            let way = f.to - f.from;
            let along = ((since - trip * f.every) * f.speed).min(way.len());
            let back = trip as i64 % 2 != 0;
            let (start, dir) = if back { (f.to, -way.unit()) } else { (f.from, way.unit()) };
            let sailing = since >= 0.0 && along < way.len();
            b.pos = if since < 0.0 { f.from } else { start + dir * along };
            b.angle = dir.angle();
            b.vel = if sailing { dir * f.speed } else { v(0.0, 0.0) };
            b.place();
        }
    }

    fn small_step(&mut self) {
        for i in 0..self.tugs.len() {
            let water = self.water_at(self.tugs[i].body.pos);
            let hook = self.hook_point(i);
            let t = &mut self.tugs[i];
            // Push, less as it gathers way
            let through = t.body.vel - water;
            let ahead = through.dot(t.thrust.unit()).clamp(0.0, TUG_SPEED);
            let mut force = t.thrust * (TUG_PULL * (1.0 - PULL_LOST * ahead / TUG_SPEED));
            // Drag that lets the push just reach full speed
            let k = TUG_PULL * (1.0 - PULL_LOST) / (TUG_SPEED * TUG_SPEED);
            let (f, s) = (through.dot(t.body.dir), through.dot(t.body.dir.perp()));
            force -= t.body.dir * (k * f * f.abs() + 1500.0 * f);
            force -= t.body.dir.perp() * (4.0 * k * s * s.abs() + 6000.0 * s);
            // The bow comes round to where it is pushing
            let push = t.thrust.len();
            let mut torque = -t.body.spin * 1.6e6;
            if push > 0.05 {
                let off = wrap(t.thrust.angle() - t.body.angle);
                torque += off.clamp(-1.0, 1.0) * 1.5e6 * push.min(1.0);
            }
            if let Some(r) = &mut t.rope {
                let l = &mut self.loads[r.load];
                let end = l.body.at(l.bollards[r.bollard]);
                let (pull, back) = r.step((hook, t.body.vel_at(hook)), (end, l.body.vel_at(end)), ROPE_STRENGTH, DT);
                force += pull;
                torque += (hook - t.body.pos).cross(pull);
                l.body.impulse(end, back * DT);
            }
            t.body.vel += force * (DT * t.body.inv_mass);
            t.body.spin += torque * (DT * t.body.inv_inertia);
        }
        for i in 0..self.loads.len() {
            let water = self.water_at(self.loads[i].body.pos);
            let l = &mut self.loads[i];
            let through = l.body.vel - water;
            let k = 0.5 * WATER_DENSITY * BLUFF * l.draught;
            let (f, s) = (through.dot(l.body.dir), through.dot(l.body.dir.perp()));
            let force = l.body.dir * -(k * l.width * f * f.abs() + 0.004 * l.mass * f)
                + l.body.dir.perp() * -(k * l.length * s * s.abs() + 0.01 * l.mass * s);
            // The same drag along the length, turning
            let w = l.body.spin;
            let torque = -(k * w * w.abs() * l.length.powi(4) / 32.0 + 0.01 * l.mass * l.length * l.length / 12.0 * w);
            l.body.vel += force * (DT * l.body.inv_mass);
            l.body.spin += torque * (DT * l.body.inv_inertia);
        }
        for b in self.tugs.iter_mut().map(|t| &mut t.body).chain(self.loads.iter_mut().map(|l| &mut l.body)) {
            b.pos += b.vel * DT;
            b.angle += b.spin * DT;
            b.place();
        }
        self.contacts();
        self.ropes_around_things();
        for i in 0..self.tugs.len() {
            let t = &mut self.tugs[i];
            if t.rope.as_ref().map_or(false, |r| r.tension > ROPE_STRENGTH * 0.95) {
                t.rope = None;
                t.waiting = NEW_ROPE;
                t.snaps += 1;
                self.events.push(Event::Snapped(i));
            }
        }
    }

    fn contacts(&mut self) {
        let mut still: Vec<&mut Body> = self.walls.iter_mut().collect();
        if let Some(f) = &mut self.ferry {
            still.push(f);
        }
        let n = self.tugs.len();
        for i in 0..n {
            let (a, b) = self.tugs.split_at_mut(i + 1);
            for o in b.iter_mut() {
                meet(&mut a[i].body, &mut o.body);
            }
            for w in still.iter_mut() {
                meet(&mut a[i].body, w);
            }
        }
        let m = self.loads.len();
        for i in 0..m {
            let mut worst = 0.0f64;
            let (a, b) = self.loads.split_at_mut(i + 1);
            for w in still.iter_mut() {
                worst = worst.max(meet(&mut a[i].body, w));
            }
            for t in self.tugs.iter_mut() {
                // Tugs are all fender: only charging at it does harm
                worst = worst.max((meet(&mut a[i].body, &mut t.body) - FENDER) * 0.6);
            }
            for (k, o) in b.iter_mut().enumerate() {
                let hit = meet(&mut a[i].body, &mut o.body);
                worst = worst.max(hit);
                if hurt(o, hit) {
                    self.events.push(Event::Hit(i + 1 + k, hit));
                }
            }
            if hurt(&mut a[i], worst) {
                self.events.push(Event::Hit(i, worst));
            }
        }
    }

    fn ropes_around_things(&mut self) {
        for i in 0..self.tugs.len() {
            let Some(mut r) = self.tugs[i].rope.take() else { continue };
            let a = self.hook_point(i);
            let end = self.loads[r.load].body.at(self.loads[r.load].bollards[r.bollard]);
            for w in self.walls.iter_mut() {
                r.avoid(w, a, end, false);
            }
            if let Some(f) = &mut self.ferry {
                r.avoid(f, a, end, false);
            }
            for (k, l) in self.loads.iter_mut().enumerate() {
                let own = k == r.load;
                r.avoid(&mut l.body, a, end, own);
            }
            if r.tension > TAUT {
                for (k, t) in self.tugs.iter_mut().enumerate() {
                    if k != i {
                        r.avoid(&mut t.body, a, end, false);
                    }
                }
            }
            self.tugs[i].rope = Some(r);
        }
    }

    fn judge(&mut self) {
        for (i, l) in self.loads.iter_mut().enumerate() {
            if l.done {
                continue;
            }
            if l.damage >= 1.0 {
                self.outcome = Outcome::Lost;
                return;
            }
            // Either end first will do
            let off = wrap((l.body.angle - l.berth.angle) * 2.0) / 2.0;
            let lying = (l.body.pos - l.berth.pos).len() < NEAR && off.abs() < STRAIGHT && (l.held > 0.0 || l.body.vel.len() < CATCH);
            l.held = if lying { l.held + FRAME } else { 0.0 };
            if lying {
                // Drawn in and straightened by the shore lines
                let ease = 1.0 - 4.0 * FRAME / HOLD;
                l.body.vel = l.body.vel * ease + (l.berth.pos - l.body.pos) * (0.35 * (1.0 - ease) * 4.0);
                l.body.spin = l.body.spin * ease - off * (0.35 * (1.0 - ease) * 4.0);
            }
            if l.held >= HOLD {
                l.done = true;
                // Tied up for good
                l.body.inv_mass = 0.0;
                l.body.inv_inertia = 0.0;
                l.body.vel = v(0.0, 0.0);
                l.body.spin = 0.0;
                self.events.push(Event::Berthed(i));
                for t in self.tugs.iter_mut() {
                    if t.rope.as_ref().map_or(false, |r| r.load == i) {
                        t.rope = None;
                    }
                }
            }
        }
        if self.loads.iter().all(|l| l.done) {
            self.outcome = Outcome::Won;
        }
    }

    /// The exact state, boiled down: equal on two machines only if every bit is
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |x: f64| {
            for b in x.to_bits().to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        };
        for b in self.tugs.iter().map(|t| &t.body).chain(self.loads.iter().map(|l| &l.body)) {
            for x in [b.pos.x, b.pos.y, b.angle, b.vel.x, b.vel.y, b.spin] {
                add(x);
            }
        }
        for r in self.tugs.iter().filter_map(|t| t.rope.as_ref()) {
            add(r.length);
            for n in &r.nodes {
                add(n.x);
                add(n.y);
            }
        }
        h
    }
}

/// A blow above walking-pace bumps the load; twice the speed, four times the harm
fn hurt(l: &mut Load, speed: f64) -> bool {
    if speed < 0.35 || l.done {
        return false;
    }
    // No single blow ends a game
    l.damage = (l.damage + (0.12 * speed * speed).min(0.35)).min(1.0);
    true
}

/// Two things touch: push them apart, take away the closing speed, rub.
/// Returns the closing speed.
fn meet(a: &mut Body, b: &mut Body) -> f64 {
    let reach = |s: &Body| s.shape.iter().map(|p| p.dot(*p)).fold(0.0, f64::max).sqrt();
    if (a.pos - b.pos).len() > reach(a) + reach(b) {
        return 0.0;
    }
    let Some((depth, n, at)) = overlap(&a.world, &b.world) else { return 0.0 };
    let arm = |s: &Body, d: V| {
        let c = (at - s.pos).cross(d);
        s.inv_mass + c * c * s.inv_inertia
    };
    let give = arm(a, n) + arm(b, n);
    if give <= 0.0 {
        return 0.0;
    }
    let push = n * ((depth - 0.01).max(0.0) * 0.2 / give);
    a.shift(at, -push);
    b.shift(at, push);
    let rel = b.vel_at(at) - a.vel_at(at);
    let closing = -rel.dot(n);
    if closing > 0.0 {
        let j = closing * 1.1 / give;
        a.impulse(at, n * -j);
        b.impulse(at, n * j);
        let t = n.perp();
        let slide = (b.vel_at(at) - a.vel_at(at)).dot(t);
        let f = (-slide / (arm(a, t) + arm(b, t))).clamp(-0.3 * j, 0.3 * j);
        a.impulse(at, t * -f);
        b.impulse(at, t * f);
    }
    a.place();
    b.place();
    closing.max(0.0)
}

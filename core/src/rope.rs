//! A towing rope: a chain of points joined by nylon.

use crate::geom::*;

/// Points between the two ends
pub const NODES: usize = 15;
const PIECES: f64 = (NODES + 1) as f64;
/// Rope and the water it drags along. The rope itself is about 0.7 kg/m; a
/// heavier point keeps the sums stable and does not matter beside 55 tonnes.
const NODE_MASS: f64 = 40.0;
const NODE_DRAG: f64 = 60.0;
/// Below this a rope hangs under the water and boats pass over it
pub const TAUT: f64 = 6_000.0;

/// How stretched nylon has to be for each share of its breaking load. The first
/// three are a maker's figures for a mooring rope (Samson Nylomoor 8), the last
/// is another maker's stretch at break (Marlow braided nylon).
const STRETCH: [(f64, f64); 5] =
    [(0.0, 0.0), (0.051, 0.1), (0.088, 0.2), (0.125, 0.3), (0.205, 1.0)];

pub fn fraction_of_strength(strain: f64) -> f64 {
    if strain <= 0.0 {
        return 0.0;
    }
    for w in STRETCH.windows(2) {
        let ((e0, f0), (e1, f1)) = (w[0], w[1]);
        if strain <= e1 || e1 == 0.205 {
            return f0 + (f1 - f0) * (strain - e0) / (e1 - e0);
        }
    }
    1.0
}

#[derive(Clone, Debug)]
pub struct Rope {
    pub load: usize,
    pub bollard: usize,
    /// Unstretched length let out
    pub length: f64,
    pub nodes: [V; NODES],
    vels: [V; NODES],
    /// Pull at the tug, evened out over a few hundredths of a second
    pub tension: f64,
}

impl Rope {
    pub fn new(load: usize, bollard: usize, length: f64, from: V, to: V) -> Rope {
        let mut nodes = [v(0.0, 0.0); NODES];
        for (i, n) in nodes.iter_mut().enumerate() {
            *n = from + (to - from) * ((i + 1) as f64 / PIECES);
        }
        Rope { load, bollard, length, nodes, vels: [v(0.0, 0.0); NODES], tension: 0.0 }
    }

    /// Moves the rope on; returns the pull on the tug end and on the load end.
    pub fn step(&mut self, a: (V, V), b: (V, V), breaking: f64, dt: f64) -> (V, V) {
        let rest = self.length / PIECES;
        let mut force = [v(0.0, 0.0); NODES + 2];
        let at = |r: &Rope, i: usize| match i {
            0 => a,
            i if i == NODES + 1 => b,
            i => (r.nodes[i - 1], r.vels[i - 1]),
        };
        let mut most = 0.0f64;
        for i in 0..=NODES {
            let ((p, pv), (q, qv)) = (at(self, i), at(self, i + 1));
            let d = q - p;
            let l = d.len();
            if l > rest {
                let u = d * (1.0 / l);
                let pull = fraction_of_strength(l / rest - 1.0) * breaking;
                most = most.max(pull);
                let damp = (qv - pv).dot(u) * 1500.0;
                let f = u * (pull + damp).max(0.0);
                force[i] += f;
                force[i + 1] -= f;
            }
        }
        for i in 0..NODES {
            self.vels[i] += (force[i + 1] - self.vels[i] * NODE_DRAG) * (dt / NODE_MASS);
            self.nodes[i] += self.vels[i] * dt;
        }
        self.tension += (most - self.tension) * (dt / 0.03).min(1.0);
        (force[0], force[NODES + 1])
    }

    /// Keeps the rope outside a body, going round its corners
    pub fn avoid(&mut self, b: &mut Body, a: V, end: V, own: bool) {
        let corner = 0.35;
        // Nowhere near: the usual case
        let size = b.shape.iter().map(|p| p.dot(*p)).fold(0.0, f64::max).sqrt() + corner;
        let (mut lo, mut hi) = (v(a.x.min(end.x), a.y.min(end.y)), v(a.x.max(end.x), a.y.max(end.y)));
        for n in &self.nodes {
            lo = v(lo.x.min(n.x), lo.y.min(n.y));
            hi = v(hi.x.max(n.x), hi.y.max(n.y));
        }
        if b.pos.x + size < lo.x || b.pos.x - size > hi.x || b.pos.y + size < lo.y || b.pos.y - size > hi.y {
            return;
        }
        // Beside its own bollard the rope may touch the hull
        let last = if own { NODES } else { NODES + 1 };
        for i in 0..NODES {
            if let Some((depth, n)) = inside(&b.world, self.nodes[i]) {
                self.push(i, b, n, depth, 1.0);
            }
        }
        for k in 0..b.world.len() {
            let c = b.world[k];
            for i in 0..last {
                let p = if i == 0 { a } else { self.nodes[i - 1] };
                let q = if i == NODES { end } else { self.nodes[i] };
                let d = q - p;
                let t = ((c - p).dot(d) / d.dot(d).max(1e-9)).clamp(0.0, 1.0);
                let near = p + d * t;
                let gap = near - c;
                let l = gap.len();
                // The outside of the corner, whichever side the rope is on now
                let out = (c - b.pos).unit();
                if l < corner {
                    let n = if l > 1e-6 && gap.dot(out) > 0.0 { gap * (1.0 / l) } else { out };
                    let depth = if gap.dot(out) > 0.0 { corner - l } else { corner + l };
                    if i > 0 {
                        self.push(i - 1, b, n, depth, 1.0 - t);
                    }
                    if i < NODES {
                        self.push(i, b, n, depth, t);
                    }
                }
            }
        }
    }

    fn push(&mut self, i: usize, b: &mut Body, n: V, depth: f64, share: f64) {
        if share <= 0.0 {
            return;
        }
        let p = self.nodes[i];
        self.nodes[i] += n * (depth * share);
        let into = (self.vels[i] - b.vel_at(p)).dot(n);
        if into < 0.0 {
            let j = n * (-into * share);
            self.vels[i] += j;
            b.impulse(p, -(j * NODE_MASS));
        }
    }
}

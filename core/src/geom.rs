use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V {
    pub x: f64,
    pub y: f64,
}
pub const fn v(x: f64, y: f64) -> V {
    V { x, y }
}
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for V {
    type Output = V;
    fn mul(self, k: f64) -> V {
        v(self.x * k, self.y * k)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        v(-self.x, -self.y)
    }
}
impl AddAssign for V {
    fn add_assign(&mut self, o: V) {
        *self = *self + o;
    }
}
impl SubAssign for V {
    fn sub_assign(&mut self, o: V) {
        *self = *self - o;
    }
}
impl V {
    pub fn dot(self, o: V) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: V) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    /// Unit vector, or zero
    pub fn unit(self) -> V {
        let l = self.len();
        if l > 1e-9 {
            self * (1.0 / l)
        } else {
            v(0.0, 0.0)
        }
    }
    /// A quarter turn
    pub fn perp(self) -> V {
        v(-self.y, self.x)
    }
    pub fn of_angle(a: f64) -> V {
        v(libm::cos(a), libm::sin(a))
    }
    pub fn angle(self) -> f64 {
        libm::atan2(self.y, self.x)
    }
}

/// Angle brought into -pi..pi
pub fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    a - t * ((a + t / 2.0) / t).floor()
}

/// A rigid convex shape. `inv_mass` 0 never moves by force.
#[derive(Clone, Debug)]
pub struct Body {
    pub pos: V,
    pub angle: f64,
    pub vel: V,
    pub spin: f64,
    pub inv_mass: f64,
    pub inv_inertia: f64,
    pub shape: Vec<V>,
    pub world: Vec<V>,
    pub dir: V,
}

impl Body {
    pub fn new(pos: V, angle: f64, shape: Vec<V>, mass: f64, inertia: f64) -> Body {
        let inv = |m: f64| if m > 0.0 { 1.0 / m } else { 0.0 };
        let mut b = Body {
            pos,
            angle,
            vel: v(0.0, 0.0),
            spin: 0.0,
            inv_mass: inv(mass),
            inv_inertia: inv(inertia),
            world: shape.clone(),
            shape,
            dir: v(1.0, 0.0),
        };
        b.place();
        b
    }
    pub fn place(&mut self) {
        self.dir = V::of_angle(self.angle);
        for i in 0..self.shape.len() {
            self.world[i] = self.at(self.shape[i]);
        }
    }
    /// A point fixed to the body, in the world
    pub fn at(&self, local: V) -> V {
        self.pos + self.dir * local.x + self.dir.perp() * local.y
    }
    pub fn vel_at(&self, p: V) -> V {
        self.vel + (p - self.pos).perp() * self.spin
    }
    pub fn impulse(&mut self, p: V, j: V) {
        self.vel += j * self.inv_mass;
        self.spin += (p - self.pos).cross(j) * self.inv_inertia;
    }
    pub fn shift(&mut self, p: V, d: V) {
        self.pos += d * self.inv_mass;
        self.angle += (p - self.pos).cross(d) * self.inv_inertia;
    }
}

/// For a point inside a convex, anticlockwise shape: how deep, and which way out
pub fn inside(shape: &[V], p: V) -> Option<(f64, V)> {
    let mut best = (f64::MAX, v(0.0, 0.0));
    for i in 0..shape.len() {
        let a = shape[i];
        let n = -(shape[(i + 1) % shape.len()] - a).unit().perp();
        let depth = -(p - a).dot(n);
        if depth <= 0.0 {
            return None;
        }
        if depth < best.0 {
            best = (depth, n);
        }
    }
    Some(best)
}

/// Overlap of two convex shapes: depth, direction from a to b, and where
pub fn overlap(a: &[V], b: &[V]) -> Option<(f64, V, V)> {
    let mut best = (f64::MAX, v(0.0, 0.0));
    for (s, o, sign) in [(a, b, 1.0), (b, a, -1.0)] {
        for i in 0..s.len() {
            let n = -(s[(i + 1) % s.len()] - s[i]).unit().perp();
            let near = o.iter().map(|q| (*q - s[i]).dot(n)).fold(f64::MAX, f64::min);
            if near >= 0.0 {
                return None;
            }
            if -near < best.0 {
                best = (-near, n * sign);
            }
        }
    }
    let mut at = v(0.0, 0.0);
    let mut n = 0.0;
    for q in a.iter().filter(|q| inside(b, **q).is_some()) {
        at += *q;
        n += 1.0;
    }
    for q in b.iter().filter(|q| inside(a, **q).is_some()) {
        at += *q;
        n += 1.0;
    }
    if n == 0.0 {
        // Edges crossing with no corner inside: the corner of b that is deepest
        let mut deepest = f64::MAX;
        for q in b {
            let d = q.dot(best.1);
            if d < deepest {
                deepest = d;
                at = *q;
            }
        }
        n = 1.0;
    }
    Some((best.0, best.1, at * (1.0 / n)))
}

pub fn box_shape(length: f64, width: f64) -> Vec<V> {
    let (l, w) = (length / 2.0, width / 2.0);
    vec![v(-l, -w), v(l, -w), v(l, w), v(-l, w)]
}

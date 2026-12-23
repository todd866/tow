//! Plain shapes into a PNG, for looking at games on a machine with no screen.
use crate::{crew::Skill, play};
use tow_core::*;

pub type Colour = [u8; 3];
pub const TUGS: [Colour; 4] = [[255, 99, 88], [77, 208, 255], [126, 231, 135], [255, 214, 82]];

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}
impl Canvas {
    pub fn new(w: usize, h: usize, c: Colour) -> Canvas {
        Canvas { w, h, px: c.iter().copied().cycle().take(w * h * 3).collect() }
    }
    fn dot(&mut self, x: i64, y: i64, c: Colour) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 3;
            self.px[i..i + 3].copy_from_slice(&c);
        }
    }
    pub fn line(&mut self, a: V, b: V, thick: f64, c: Colour) {
        let n = ((b - a).len() * 2.0) as i64 + 1;
        let r = (thick / 2.0).max(0.5);
        for i in 0..=n {
            let p = a + (b - a) * (i as f64 / n as f64);
            let (x0, x1, y0, y1) = ((p.x - r).round() as i64, (p.x + r).round() as i64, (p.y - r).round() as i64, (p.y + r).round() as i64);
            for y in y0..y1.max(y0 + 1) {
                for x in x0..x1.max(x0 + 1) {
                    self.dot(x, y, c);
                }
            }
        }
    }
    pub fn fill(&mut self, s: &[V], c: Colour) {
        let (lo, hi) = s.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        for y in lo.max(0.0) as i64..=(hi.min(self.h as f64)) as i64 {
            let yc = y as f64 + 0.5;
            let mut xs: Vec<f64> = (0..s.len())
                .filter_map(|i| {
                    let (a, b) = (s[i], s[(i + 1) % s.len()]);
                    ((a.y <= yc) != (b.y <= yc)).then(|| a.x + (yc - a.y) / (b.y - a.y) * (b.x - a.x))
                })
                .collect();
            xs.sort_by(f64::total_cmp);
            for p in xs.chunks_exact(2) {
                for x in p[0].round() as i64..p[1].round() as i64 {
                    self.dot(x, y, c);
                }
            }
        }
    }
    pub fn save(&self, path: &str) {
        let table: Vec<u32> = (0..256u32).map(|n| (0..8).fold(n, |c, _| if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 })).collect();
        let crc = |b: &[u8]| !b.iter().fold(!0u32, |c, x| table[((c ^ *x as u32) & 255) as usize] ^ (c >> 8));
        let mut raw = vec![];
        for row in self.px.chunks(self.w * 3) {
            raw.push(0);
            raw.extend_from_slice(row);
        }
        let mut z = vec![0x78, 1];
        let parts = raw.chunks(65535).count();
        for (i, part) in raw.chunks(65535).enumerate() {
            z.push((i + 1 == parts) as u8);
            z.extend_from_slice(&(part.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(part.len() as u16)).to_le_bytes());
            z.extend_from_slice(part);
        }
        let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), x| ((a + *x as u32) % 65521, (b + (a + *x as u32) % 65521) % 65521));
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut head = vec![];
        head.extend_from_slice(&(self.w as u32).to_be_bytes());
        head.extend_from_slice(&(self.h as u32).to_be_bytes());
        head.extend_from_slice(&[8, 2, 0, 0, 0]);
        for (kind, data) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut c = kind.to_vec();
            c.extend_from_slice(data);
            out.extend_from_slice(&c);
            out.extend_from_slice(&crc(&c).to_be_bytes());
        }
        std::fs::write(path, out).expect("cannot write the picture");
    }
}

/// The whole water, `k` pixels to the metre
pub fn picture(g: &Game, k: f64, trail: &[Vec<V>]) -> Canvas {
    let mut c = Canvas::new((256.0 * k) as usize, (144.0 * k) as usize, [20, 48, 74]);
    let s = |p: V| p * k;
    let shape = |b: &Body| b.world.iter().map(|p| s(*p)).collect::<Vec<_>>();
    if g.level.current.len() > 0.0 {
        let (a, b) = g.level.current_x;
        for x in ((a as i64)..(b as i64)).step_by(14) {
            for y in (8..144).step_by(18) {
                let p = v(x as f64 + 7.0, y as f64);
                c.line(s(p), s(p + g.level.current.unit() * 6.0), 1.0, [48, 88, 122]);
            }
        }
    }
    for w in &g.walls {
        c.fill(&shape(w), [96, 100, 108]);
    }
    for l in &g.loads {
        let spot = Body::new(l.berth.pos, l.berth.angle, vec![v(-l.length / 2.0 - 1.5, -l.width / 2.0 - 1.5), v(l.length / 2.0 + 1.5, -l.width / 2.0 - 1.5), v(l.length / 2.0 + 1.5, l.width / 2.0 + 1.5), v(-l.length / 2.0 - 1.5, l.width / 2.0 + 1.5)], 0.0, 0.0);
        let q = shape(&spot);
        for i in 0..4 {
            c.line(q[i], q[(i + 1) % 4], 2.0, [235, 235, 235]);
        }
    }
    for (i, t) in trail.iter().enumerate() {
        let col = if i < g.loads.len() { [150, 130, 100] } else { TUGS[i - g.loads.len()].map(|x| x / 2) };
        for w in t.windows(2) {
            c.line(s(w[0]), s(w[1]), 1.0, col);
        }
    }
    for l in &g.loads {
        let hurt = (l.damage * 200.0) as u8;
        c.fill(&shape(&l.body), if l.done { [150, 200, 150] } else { [205, 170u8.saturating_sub(hurt / 2), 110u8.saturating_sub(hurt / 2)] });
        c.line(s(l.body.at(v(l.length * 0.3, 0.0))), s(l.body.at(v(l.length * 0.45, 0.0))), 2.0, [90, 70, 40]);
    }
    if let Some(f) = &g.ferry {
        c.fill(&shape(f), [240, 240, 240]);
    }
    for (i, t) in g.tugs.iter().enumerate() {
        if let Some(r) = &t.rope {
            let mut p = vec![g.hook_point(i)];
            p.extend_from_slice(&r.nodes);
            p.push(g.loads[r.load].body.at(g.loads[r.load].bollards[r.bollard]));
            let f = (r.tension / ROPE_STRENGTH * 2.0).min(1.0);
            let col = if r.tension < 6000.0 { [90, 120, 140] } else { [255, (230.0 * (1.0 - f)) as u8 + 25, (200.0 * (1.0 - f)) as u8] };
            for w in p.windows(2) {
                c.line(s(w[0]), s(w[1]), if r.tension < 6000.0 { 1.0 } else { 2.0 }, col);
            }
        }
        c.fill(&shape(&t.body), TUGS[i]);
        c.line(s(t.body.pos), s(t.body.pos - t.thrust * 9.0), 1.0, [255, 255, 255]);
    }
    c
}

/// Twelve moments of one game on a sheet, left to right and down
pub fn film(level: usize, tugs: usize, skill: Skill, seed: u64, path: &str) {
    let total = play(level, tugs, skill, seed, 180.0, |_| ());
    let (cols, rows, k) = (3, 4, 2.0);
    let every = total.time / (cols * rows) as f64;
    let mut shots = vec![];
    let mut trail: Vec<Vec<V>> = vec![];
    let mut next = every;
    let mut n = 0u32;
    play(level, tugs, skill, seed, 180.0, |g| {
        if n % 20 == 0 {
            let now: Vec<V> = g.loads.iter().map(|l| l.body.pos).chain(g.tugs.iter().map(|t| t.body.pos)).collect();
            trail.resize(now.len(), vec![]);
            for (t, p) in trail.iter_mut().zip(now) {
                t.push(p);
                if t.len() > 45 {
                    t.remove(0);
                }
            }
        }
        n += 1;
        if g.time >= next - 0.02 && shots.len() < cols * rows {
            shots.push(picture(g, k, &trail));
            next += every;
        }
    });
    let (w, h) = (shots[0].w, shots[0].h);
    let mut sheet = Canvas::new(cols * (w + 6), rows * (h + 6), [0, 0, 0]);
    for (i, s) in shots.iter().enumerate() {
        let (x, y) = ((i % cols) * (w + 6), (i / cols) * (h + 6));
        for r in 0..h {
            let to = ((y + r) * sheet.w + x) * 3;
            sheet.px[to..to + w * 3].copy_from_slice(&s.px[r * w * 3..(r + 1) * w * 3]);
        }
    }
    sheet.save(path);
    println!("{} with {tugs}, {skill:?}: {:?} in {:.0} s, damage {:.0}%, {} ropes broken, a picture every {every:.0} s", tow_core::level(level).name, total.outcome, total.time, total.damage * 100.0, total.snaps);
}

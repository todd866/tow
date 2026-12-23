//! The five levels. The water is 256 m by 144 m and all of it is on screen.

use crate::geom::*;

pub const LEVELS: usize = 5;
pub const WATER: V = v(256.0, 144.0);

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub pos: V,
    pub angle: f64,
}
#[derive(Clone, Debug)]
pub struct LoadSpec {
    pub start: Spot,
    pub berth: Spot,
    pub length: f64,
    pub width: f64,
    /// Tonnes for each tug playing
    pub tonnes_each: f64,
}
#[derive(Clone, Debug)]
pub struct Ferry {
    pub from: V,
    pub to: V,
    pub speed: f64,
    /// Harbour seconds between setting out one way and the other
    pub every: f64,
    pub first: f64,
}
#[derive(Clone, Debug)]
pub struct Level {
    pub name: &'static str,
    pub hint: &'static str,
    pub loads: Vec<LoadSpec>,
    /// Quays: centre and size
    pub quays: Vec<(V, V)>,
    /// Water moving along, between two x positions
    pub current: V,
    pub current_x: (f64, f64),
    pub ferry: Option<Ferry>,
    pub tugs: [V; 4],
    /// Seconds for the best rating
    pub par: f64,
}

const FLAT: f64 = 0.0;
const UP: f64 = std::f64::consts::FRAC_PI_2;

fn barge(start: (f64, f64, f64), berth: (f64, f64, f64)) -> LoadSpec {
    LoadSpec {
        start: Spot { pos: v(start.0, start.1), angle: start.2 },
        berth: Spot { pos: v(berth.0, berth.1), angle: berth.2 },
        length: 36.0,
        width: 11.0,
        tonnes_each: 160.0,
    }
}

pub fn level(i: usize) -> Level {
    let still = v(0.0, 0.0);
    let all = (0.0, WATER.x);
    let quay = |x: f64, y: f64, w: f64, h: f64| (v(x, y), v(w, h));
    let left = [v(20.0, 40.0), v(20.0, 104.0), v(20.0, 58.0), v(20.0, 86.0)];
    match i {
        0 => Level {
            name: "Across",
            hint: "Pull it over, then stop it. It does not stop by itself.",
            loads: vec![barge((62.0, 72.0, FLAT), (196.0, 72.0, FLAT))],
            quays: vec![quay(196.0, 52.0, 60.0, 14.0)],
            current: still,
            current_x: all,
            ferry: None,
            tugs: left,
            par: 65.0,
        },
        1 => Level {
            name: "Quarter turn",
            hint: "Someone turns it. Someone stops it turning.",
            loads: vec![barge((56.0, 98.0, FLAT), (190.0, 52.0, UP))],
            quays: vec![quay(169.0, 48.0, 16.0, 44.0), quay(211.0, 48.0, 16.0, 44.0)],
            current: still,
            current_x: all,
            ferry: None,
            tugs: left,
            par: 100.0,
        },
        2 => Level {
            name: "The gap",
            hint: "The water runs down the screen between the walls. Aim high.",
            loads: vec![barge((44.0, 72.0, FLAT), (212.0, 72.0, FLAT))],
            quays: vec![quay(156.0, 28.0, 12.0, 56.0), quay(156.0, 118.0, 12.0, 52.0)],
            current: v(0.0, 0.7),
            current_x: (70.0, 145.0),
            ferry: None,
            tugs: left,
            par: 80.0,
        },
        3 => Level {
            name: "The ferry",
            hint: "The ferry does not stop for you.",
            loads: vec![barge((56.0, 100.0, FLAT), (206.0, 36.0, FLAT))],
            quays: vec![quay(206.0, 16.0, 60.0, 14.0)],
            current: still,
            current_x: all,
            ferry: Some(Ferry {
                from: v(132.0, -30.0),
                to: v(132.0, 174.0),
                speed: 4.0,
                every: 74.0,
                first: 20.0,
            }),
            tugs: left,
            par: 85.0,
        },
        _ => {
            let mut a = barge((50.0, 44.0, FLAT), (206.0, 30.0, FLAT));
            let mut b = barge((50.0, 100.0, FLAT), (206.0, 114.0, FLAT));
            for l in [&mut a, &mut b] {
                l.length = 24.0;
                l.width = 9.0;
                l.tonnes_each = 80.0;
            }
            Level {
                name: "Two at once",
                hint: "Two loads and moving water. Leave one alone and it goes its own way.",
                loads: vec![a, b],
                quays: vec![quay(140.0, 72.0, 50.0, 16.0), quay(206.0, 72.0, 40.0, 12.0)],
                current: v(0.0, 0.35),
                current_x: (30.0, 230.0),
                ferry: None,
                tugs: [v(20.0, 30.0), v(20.0, 114.0), v(20.0, 58.0), v(20.0, 86.0)],
                par: 100.0,
            }
        }
    }
}

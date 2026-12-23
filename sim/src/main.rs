//! Plays Tow with scripted crews and prints or draws what happened.
//!
//!   tow-sim table [games]              every level, two to four tugs, each kind of crew
//!   tow-sim hash                       fingerprints, to compare with the web build
//!   tow-sim film LEVEL TUGS CREW SEED OUT.png   one game as pictures over time
mod crew;
mod draw;

use crew::{Crew, Skill};
use tow_core::*;

pub struct Report {
    pub outcome: Outcome,
    pub time: f64,
    pub damage: f64,
    pub snaps: u32,
    pub hits: u32,
    /// Share of the time each tug's rope was pulling
    pub taut: f64,
    /// Share of the time at least two ropes pulled against each other
    pub opposed: f64,
    /// Times the load went past the berth and had to come back
    pub overshoots: u32,
}

pub fn play(level: usize, tugs: usize, skill: Skill, seed: u64, limit: f64, mut each: impl FnMut(&Game)) -> Report {
    let mut g = Game::new(level, tugs);
    let mut crew = Crew::new(&g, skill, seed);
    let (mut hits, mut taut, mut opposed, mut frames, mut overshoots) = (0, 0.0, 0.0, 0.0, 0);
    let mut was_near = vec![false; g.loads.len()];
    while g.outcome == Outcome::Playing && g.time < limit {
        let inputs = crew.think(&g);
        g.step(&inputs);
        each(&g);
        hits += g.events.iter().filter(|e| matches!(e, Event::Hit(..))).count() as u32;
        frames += 1.0;
        let pulls: Vec<V> = (0..tugs)
            .filter_map(|i| {
                let r = g.tugs[i].rope.as_ref()?;
                (r.tension > 15_000.0).then(|| (r.nodes[NODES - 2] - r.nodes[NODES - 1]).unit() * r.tension)
            })
            .collect();
        taut += pulls.len() as f64 / tugs as f64;
        let against = pulls.iter().any(|a| pulls.iter().any(|b| a.unit().dot(b.unit()) < -0.2));
        opposed += against as u32 as f64;
        for (i, l) in g.loads.iter().enumerate() {
            let near = (l.body.pos - l.berth.pos).len() < 6.0;
            overshoots += (was_near[i] && !near && !l.done) as u32;
            was_near[i] = near;
        }
    }
    Report {
        outcome: g.outcome,
        time: g.time,
        damage: g.loads.iter().map(|l| l.damage).fold(0.0, f64::max),
        snaps: g.tugs.iter().map(|t| t.snaps).sum(),
        hits,
        taut: taut / frames,
        opposed: opposed / frames,
        overshoots,
    }
}

fn table(games: u64, only: &str) {
    println!("level          tugs crew      won   time (min-max)   damage snaps  hits  taut opposed overshot");
    for level in 0..LEVELS {
        for tugs in 1..=4 {
            for skill in [Skill::Careless, Skill::Push, Skill::Fair, Skill::Good] {
                if !only.is_empty() && !format!("{skill:?}").eq_ignore_ascii_case(only) {
                    continue;
                }
                let r: Vec<Report> = std::thread::scope(|t| {
                    let all: Vec<_> = (0..games).map(|s| t.spawn(move || play(level, tugs, skill, s, 180.0, |_| ()))).collect();
                    all.into_iter().map(|h| h.join().unwrap()).collect()
                });
                let won: Vec<&Report> = r.iter().filter(|r| r.outcome == Outcome::Won).collect();
                let mean = |f: &dyn Fn(&Report) -> f64| r.iter().map(|x| f(x)).sum::<f64>() / r.len() as f64;
                let times: Vec<f64> = won.iter().map(|r| r.time).collect();
                let t = if times.is_empty() {
                    "   -            ".to_string()
                } else {
                    format!("{:4.0} ({:3.0}-{:3.0})  ", times.iter().sum::<f64>() / times.len() as f64, times.iter().cloned().fold(f64::MAX, f64::min), times.iter().cloned().fold(0.0, f64::max))
                };
                println!(
                    "{:14} {tugs}    {:8} {:2}/{:2}  {t}  {:4.0}%  {:4.1}  {:4.1}  {:3.0}%  {:3.0}%   {:4.1}",
                    tow_core::level(level).name,
                    format!("{skill:?}"),
                    won.len(),
                    r.len(),
                    mean(&|r| r.damage) * 100.0,
                    mean(&|r| r.snaps as f64),
                    mean(&|r| r.hits as f64),
                    mean(&|r| r.taut) * 100.0,
                    mean(&|r| r.opposed) * 100.0,
                    mean(&|r| r.overshoots as f64),
                );
            }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize, or: u64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
    match a.get(1).map(String::as_str) {
        Some("film") => {
            let skill = match a[4].as_str() {
                "careless" => Skill::Careless,
                "fair" => Skill::Fair,
                "push" => Skill::Push,
                _ => Skill::Good,
            };
            draw::film(n(2, 0) as usize, n(3, 2) as usize, skill, n(5, 0), &a[6]);
        }
        // The same made-up inputs as test/page.mjs gives the web build
        Some("hash") => {
            for level in 0..LEVELS {
                let mut g = Game::new(level, 4);
                for i in 0..3600u32 {
                    let ins: Vec<Input> = (0..4u32)
                        .map(|t| {
                            let q = i / 50 * 7 + t * 5;
                            Input { stick: v((q % 5) as f64 / 2.0 - 1.0, (q % 3) as f64 - 1.0), hook: (i + t * 11) % 70 < 5, haul: q % 4 == 0, slack: q % 4 == 1 }
                        })
                        .collect();
                    g.step(&ins);
                }
                println!("{level} {}", g.hash() as u32);
            }
        }
        _ => table(n(2, 10), a.get(3).map_or("", String::as_str)),
    }
}

# Tow: an evening's test

Two to four tugs, each with a rope, move one heavy load across a harbour and stop
it in a berth. Plain shapes, one screen, five levels.

**Try it: open `www/tow.html`** in a browser. It is one file and needs no network.

| | Join | Steer | Rope on / off | Haul in | Let out |
|---|---|---|---|---|---|
| Controller | A | left stick | A | right trigger | left trigger |
| Controller, two tugs (one person) | Y | both sticks | LB, RB | LT, RT | press a stick |
| Keyboard, left | F | WASD | F | R | G |
| Keyboard, right | / | arrows | / | . | , |

Start, Enter or Space begins; 1 to 5 choose a level; Escape or Select goes back.
Rope up near a black bollard, when it has a ring. The arrow on the load shows where
it is going and turns green when it is slow enough for the berth to catch.

## The numbers

| | | From |
|---|---|---|
| Tug | 13.1 x 5.3 m, 55 t, 88 kN pull, 9.2 knots free | Damen Stan Tug 1205: 9 t bollard pull, 9.5 to 9.8 knots |
| Load | 160 t for each tug playing; 36 x 11 m | chosen |
| Its drag | coefficient 0.9 on the wetted face | Hoerner's figure for a square barge, quoted in a 1981 Canadian report |
| Rope | breaks at 350 kN; 5% longer at a tenth of that, 12.5% at three tenths, 20.5% at breaking | two makers' figures for nylon, combined (Samson, Marlow) |
| Water moving with the load | a quarter of its mass, half for turning | estimate |
| Speed of the world | twice real time | chosen, because real towing is slow to watch |

What follows from them, measured by the tests: one tug takes about 20 real seconds
to bring 320 t to 2.3 m/s; let go at 2.9 m/s it runs on for 126 m; a steady pull uses
a fifth of the rope's strength; a jerk breaks a 12 m rope at 3.75 m/s and a 40 m
rope never.

## Inside

- `core`: the game as a library. No drawing, clock, randomness or platform code, so
  it can go into a tvOS app as it is. The same inputs give the same bits natively
  and in a browser (`test/page.mjs` checks five one-minute games).
- `sim`: scripted crews. `tow-sim table 16` plays every level; `tow-sim film` draws a
  game as pictures over time, as in `pictures/`.
- `results.txt`: 960 games by scripted crews.
- `web`: the page. `./build.sh` makes `www/tow.html`.

    cargo test --release -p tow-core
    node test/page.mjs PLAYWRIGHT_CORE_FOLDER CHROMIUM

Licence: [MIT](LICENSE).

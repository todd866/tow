// node test/page.mjs PLAYWRIGHT_CORE CHROMIUM : tries www/tow.html in a browser
import { createRequire } from "node:module";
import { readFileSync, mkdirSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = resolve(dirname(fileURLToPath(import.meta.url)), ".."), out = root + "/out";
mkdirSync(out, { recursive: true });
let bad = 0; const check = (ok, what) => { console.log(ok ? "ok  " : "FAIL", what); bad += !ok; };

// The web build and the native build agree to the last bit
const { instance: { exports: t } } = await WebAssembly.instantiate(readFileSync(root + "/target/wasm32-unknown-unknown/release/tow_web.wasm"));
const web = [];
for (let level = 0; level < 5; level++) {
  t.start(level, 4);
  for (let i = 0; i < 3600; i++) {
    for (let p = 0; p < 4; p++) { const q = Math.floor(i / 50) * 7 + p * 5; t.input(p, (q % 5) / 2 - 1, q % 3 - 1, ((i + p * 11) % 70 < 5 ? 1 : 0) | (q % 4 === 0 ? 2 : 0) | (q % 4 === 1 ? 4 : 0)); }
    t.step();
  }
  web.push(`${level} ${t.hash_low() >>> 0}`);
}
const native = execFileSync(root + "/target/release/tow-sim", ["hash"]).toString().trim();
check(native === web.join("\n"), "native and web play five one-minute games to the same last bit");

const { chromium } = createRequire(import.meta.url)(process.argv[2]);
const browser = await chromium.launch({ executablePath: process.argv[3], args: ["--no-sandbox"] });
const open = async () => {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on("pageerror", e => check(false, "page error: " + e.message));
  await page.addInitScript(() => {
    const pad = i => ({ index: i, connected: true, id: "test", axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })) });
    window.fake = []; window.addPad = () => fake.push(pad(fake.length));
    navigator.getGamepads = () => fake;
    window.press = (i, b, on) => { fake[i].buttons[b] = { pressed: on, value: +on }; };
  });
  await page.goto("file://" + root + "/www/tow.html");
  await page.waitForFunction(() => window.tow);
  return page;
};
const tap = async (page, i, b) => { await page.evaluate(([i, b]) => press(i, b, true), [i, b]); await page.waitForTimeout(150); await page.evaluate(([i, b]) => press(i, b, false), [i, b]); await page.waitForTimeout(150); };

// Four controllers
let page = await open();
await page.evaluate(() => { for (let i = 0; i < 4; i++) addPad(); });
for (let i = 0; i < 4; i++) await tap(page, i, 0);
check(await page.evaluate(() => seats.length) === 4, "four controllers join with A");
await page.screenshot({ path: out + "/page-menu.png" });
await tap(page, 2, 9);
check(await page.evaluate(() => mode) === "play", "Start begins");
// A rough helmsman on each controller: to the bollard, make fast, pull right
await page.evaluate(() => {
  setInterval(() => { if (!seen || mode !== "play") return; const l = seen.loads[0];
    seen.tugs.forEach((t, i) => { const p = fake[i]; let x, y;
      const c = Math.cos(l.angle), s = Math.sin(l.angle), ex = i < 2 ? 27 : -27, ey = i % 2 ? 14 : -14;
      if (!t.rope) { x = l.x + c * ex - s * ey - t.x; y = l.y + s * ex + c * ey - t.y; press(i, 0, !!t.near && Math.hypot(x, y) < 17 && !(p.b = !p.b)); }
      else { press(i, 0, false); press(i, 6, t.rope.length < 18); x = i < 2 ? 1 : 0; y = i < 2 ? (i ? .2 : -.2) : 0; if (i > 1) { x = (l.x + c * -30 - s * ey - t.x) * .1; y = (l.y + s * -30 + c * ey - t.y) * .1; } }
      const n = Math.max(1, Math.hypot(x, y)); p.axes[0] = x / n; p.axes[1] = y / n; }); }, 50);
});
await page.waitForTimeout(24000);
const s = await page.evaluate(() => ({ ropes: seen.tugs.filter(t => t.rope).length, x: seen.loads[0].x, time: seen.time }));
check(s.ropes >= 3, `ropes made fast through the controllers: ${s.ropes}`);
check(s.x > 70, `the load is on its way: from 62 m to ${s.x.toFixed(0)} m after ${s.time.toFixed(0)} s`);
check(s.time > 20, "it keeps real time");
await page.screenshot({ path: out + "/page-play.png" });
await page.waitForTimeout(16000);
await page.screenshot({ path: out + "/page-late.png" });
await page.close();

// Two on one keyboard
page = await open();
for (const k of ["KeyF", "Slash", "Digit4", "Enter"]) { await page.keyboard.press(k, { delay: 100 }); await page.waitForTimeout(150); }
check(await page.evaluate(() => mode === "play" && seats.length === 2 && level === 3), "two join on the keyboard and pick a level");
await page.keyboard.down("KeyD"); await page.keyboard.down("ArrowRight"); await page.waitForTimeout(3000);
const both = await page.evaluate(() => seen.tugs.map(t => t.x));
check(both.every(x => x > 24), "both keyboard tugs move at the same time");
await page.waitForTimeout(8000);
await page.screenshot({ path: out + "/page-ferry.png" });
await page.keyboard.press("Escape", { delay: 100 }); await page.waitForTimeout(100);
check(await page.evaluate(() => mode) === "join", "Escape goes back");
await page.close();

// One person, two tugs
page = await open();
await page.evaluate(() => addPad()); await tap(page, 0, 3); await tap(page, 0, 9);
await page.evaluate(() => { fake[0].axes = [1, 0, 0, -1]; }); await page.waitForTimeout(1500);
const two = await page.evaluate(() => seen.tugs.map(t => [t.x, t.y]));
check(two.length === 2 && two[0][0] > 24 && two[1][1] < 100, "one controller drives two tugs");
await browser.close();
process.exit(bad ? 1 : 0);

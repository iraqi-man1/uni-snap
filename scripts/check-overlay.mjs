// Drives the overlay and settings pages in Chromium at every supported scale and checks it against real pixels.
// Needs Playwright on this machine. Run: npm run check:overlay   (add a folder to keep screenshots)
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const shots = process.argv[2];
const url = "http://localhost:1440/";
// The production build, as in the app. Run "npm run build" first; the npm script does.
const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js", "preview", "--port", "1440", "--strictPort"], { stdio: "ignore" });
for (let i = 0; !(await fetch(url).catch(() => null)); i++) {
  assert(i < 100, "vite did not start");
  await new Promise((r) => setTimeout(r, 100));
}

const browser = await chromium.launch();
async function overlay(dpr, lang = "en", [W, H] = [2400, 1440], options = {}) {
  // The same 2400 x 1440 monitor, as Windows would show it at this scale.
  const page = await browser.newPage({ viewport: { width: W / dpr, height: H / dpr }, deviceScaleFactor: dpr, ...options });
  await page.addInitScript((l) => localStorage.setItem("unisnap.lang", JSON.stringify(l)), lang);
  await page.goto(url + "?view=overlay");
  await page.waitForFunction(() => window.snap?.calls.some((c) => c.name === "ready"));
  const calls = (name) => page.evaluate((n) => window.snap.calls.filter((c) => c.name === n).map(({ image, ...c }) => ({ ...c, bytes: image?.length })), name);
  const drag = async (from, to) => {
    await page.mouse.move(from[0] / dpr, from[1] / dpr);
    await page.mouse.down();
    await page.mouse.move((from[0] + to[0]) / 2 / dpr, (from[1] + to[1]) / 2 / dpr);
    await page.mouse.move(to[0] / dpr, to[1] / dpr);
    await page.mouse.up();
  };
  return { page, calls, drag, size: () => page.getByTestId("size").textContent() };
}

async function atScale(dpr) {
  const { page, calls, drag, size } = await overlay(dpr);
  assert.equal(await page.evaluate(() => devicePixelRatio), dpr);
  await drag([301, 203], [1207, 811]);
  assert.equal(await size(), "907 × 609");

  // Inside the selection the screen shows the captured pixel itself; outside, a dimmed one.
  const seen = await page.evaluate(async (b64) => {
    const img = await createImageBitmap(await (await fetch("data:image/png;base64," + b64)).blob());
    const c = new OffscreenCanvas(img.width, img.height).getContext("2d");
    c.drawImage(img, 0, 0);
    return { size: [img.width, img.height], at: [[700, 500], [401, 303], [1101, 703], [1500, 500]].map(([x, y]) => [x, y, ...c.getImageData(x, y, 1, 1).data]) };
  }, (await page.screenshot({ scale: "device" })).toString("base64"));
  assert.deepEqual(seen.size, [2400, 1440]);
  for (const [x, y, r, g, b] of seen.at.slice(0, 3)) assert.deepEqual([r, g, b], [x & 255, y & 255, ((x >> 8) << 4) | (y >> 8)], `pixel ${x},${y}`);
  assert(seen.at[3][2] < (1500 & 255) * 0.6, "outside is dimmed");
  if (shots) await page.screenshot({ path: `${shots}/overlay-${dpr * 100}.png` });

  await drag([700, 500], [750, 480]); // move
  await drag([1257, 791], [1307, 841]); // corner
  await page.keyboard.press("Control+s");
  assert.deepEqual((await calls("save"))[0].rect, { x: 351, y: 183, w: 957, h: 659 });
  await page.keyboard.press("Enter"); // the closed dialog left the capture open
  await page.waitForFunction(() => window.snap.calls.some((c) => c.name === "cleared"));
  assert.deepEqual((await calls("copy"))[0].rect, { x: 351, y: 183, w: 957, h: 659 });
  assert.equal(await page.locator("canvas").first().isVisible(), false);

  // A second capture starts clean, and the whole monitor can be selected.
  await page.evaluate(() => window.snap.start());
  await page.waitForFunction(() => window.snap.calls.filter((c) => c.name === "ready").length === 2);
  assert.equal(await page.getByTestId("size").count(), 0);
  await drag([0, 0], [2399, 1439]);
  assert.equal(await size(), "2400 × 1440");
  await page.evaluate(() => window.snap.claimed());
  await page.getByTestId("size").waitFor({ state: "detached" });
  await page.keyboard.press("Enter"); // nothing selected: no copy
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => window.snap.calls.some((c) => c.name === "cancel"));
  assert.equal((await calls("copy")).length, 1);
  await page.close();
  return `overlay at ${dpr * 100}%`;
}

const objects = (page) => page.evaluate(() => window.snap.editor.getState().history.present);
const close = (a, b, what, by = 0.01) => assert(Math.hypot(a.x - b.x, a.y - b.y) <= by, `${what}: ${JSON.stringify([a, b])}`);
const middle = ({ start: s, tip: t, bend: b }) => ({
  x: s.x + (t.x - s.x) * b.along - (t.y - s.y) * b.across,
  y: s.y + (t.y - s.y) * b.along + (t.x - s.x) * b.across,
});
/** Counts animation frames the page asks for, to see the loop start and stop. */
const countFrames = (page) => page.evaluate(() => {
  const real = window.requestAnimationFrame;
  window.frames_ = 0;
  window.requestAnimationFrame = (f) => (window.frames_++, real(f));
});
const frames = (page) => page.evaluate(() => window.frames_);
/** Waits until no frame was asked for during 300 ms. Slow machines need more time for the same frames. */
async function settle(page) {
  for (let i = 0, seen = -1; i < 30; i++) {
    const now = await frames(page);
    if (now === seen) return now;
    seen = now;
    await page.waitForTimeout(300);
  }
  assert.fail("the animation loop never stops");
}

async function arrows(dpr) {
  const { page, drag, calls } = await overlay(dpr);
  const at = (p) => [p.x, p.y];
  await drag([200, 150], [1900, 1100]);
  await countFrames(page);
  await page.getByRole("button", { name: "Arrow" }).click();
  await drag([600, 700], [1000, 700]);
  let [a] = await objects(page);
  close(a.start, { x: 600, y: 700 }, "start");
  close(a.tip, { x: 1000, y: 700 }, "tip");
  assert.deepEqual(a.bend, { along: 0.5, across: -0.18 });

  // The spring runs for a while after the drag, then the loop stops completely.
  const settled = await settle(page);
  assert(settled > 5 && settled < 200, `the spring animates, then rests: ${settled} frames`);

  // Handles land exactly under the pointer; the bend keeps its proportions.
  await drag([1000, 700], [1200, 400]);
  [a] = await objects(page);
  close(a.tip, { x: 1200, y: 400 }, "dragged tip");
  assert.deepEqual(a.bend, { along: 0.5, across: -0.18 });
  await settle(page);
  await drag(at(middle(a)), [900, 800]);
  [a] = await objects(page);
  close(middle(a), { x: 900, y: 800 }, "dragged middle", 0.6);

  // Shift: 15 degree steps, also when pressed while the pointer rests.
  await page.mouse.move(1200 / dpr, 400 / dpr);
  await page.mouse.down();
  await page.mouse.move(1210 / dpr, 730 / dpr);
  await page.keyboard.down("Shift");
  await page.mouse.up();
  await page.keyboard.up("Shift");
  [a] = await objects(page);
  close({ x: a.tip.y, y: 0 }, { x: 700, y: 0 }, "Shift makes it level");

  await settle(page);
  const m = middle(a);
  await page.mouse.dblclick(m.x / dpr, m.y / dpr);
  [a] = await objects(page);
  assert.deepEqual(a.bend, { along: 0.5, across: 0 }, "double click makes it straight");
  if (shots) await page.screenshot({ path: `${shots}/arrow-${dpr * 100}.png` });

  // Undo to nothing and back.
  const steps = await page.evaluate(() => window.snap.editor.getState().history.past.length);
  for (let i = 0; i < steps; i++) await page.keyboard.press("Control+z");
  assert.equal((await objects(page)).length, 0);
  for (let i = 0; i < steps; i++) await page.keyboard.press("Control+y");
  assert.deepEqual((await objects(page))[0], a);

  // Esc during a drag drops only that drag. A click draws nothing.
  await page.mouse.move(400 / dpr, 300 / dpr);
  await page.mouse.down();
  await page.mouse.move(700 / dpr, 500 / dpr);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await page.mouse.click(400 / dpr, 300 / dpr);
  assert.equal((await objects(page)).length, 1);
  assert.equal((await calls("cancel")).length, 0);

  // Select tool: move, recolour, delete.
  await page.getByRole("button", { name: "Select and move" }).click();
  const c = { x: (a.start.x + a.tip.x) / 2 + 60, y: a.start.y };
  await drag([c.x, c.y + 8], [c.x + 30, c.y + 58]);
  const [b] = await objects(page);
  close(b.tip, { x: a.tip.x + 30, y: a.tip.y + 50 }, "moved");
  assert.deepEqual(b.bend, a.bend);
  await page.getByRole("radio").nth(3).click();
  await page.getByRole("button", { name: "Large" }).click();
  const [styled] = await objects(page);
  assert.equal(styled.width, 13 * dpr);
  assert.notEqual(styled.color, b.color);

  // Annotations are safe from a new selection.
  await drag([2000, 1200], [2200, 1300]);
  assert.equal((await objects(page)).length, 1);

  // Mid-spring, the copy still has the settled shape and matches the settled screen.
  await page.getByRole("button", { name: "Arrow" }).click();
  await drag([700, 300], [1500, 900]);
  await page.keyboard.press("Control+s");
  await page.waitForFunction(() => window.snap.calls.some((x) => x.name === "save"));
  await page.keyboard.press("Escape").catch(() => {});
  const result = await page.evaluate(async () => {
    const { rect, image } = window.snap.calls.find((x) => x.name === "save");
    const list = window.snap.editor.getState().history.present;
    let [touched, odd] = [0, 0];
    for (let y = 0, i = 0; y < rect.h; y++)
      for (let x = 0; x < rect.w; x++, i += 4) {
        const [X, Y] = [x + rect.x, y + rect.y];
        if (image[i] !== (X & 255) || image[i + 1] !== (Y & 255) || image[i + 2] !== (((X >> 8) << 4) | (Y >> 8))) touched++;
        if (image[i + 3] !== 255) odd++;
      }
    const at = (X, Y) => { const i = ((Y - rect.y) * rect.w + X - rect.x) * 4; return [...image.slice(i, i + 3)]; };
    // The settled middle of the arrow that was still moving: 18% of its length to the left of its line.
    const m = [Math.round(1100 + 600 * 0.18), Math.round(600 - 800 * 0.18)];
    return { rect, bytes: image.length, share: touched / (rect.w * rect.h), odd, middle: at(...m), list: list.length };
  });
  assert.deepEqual(result.rect, { x: 200, y: 150, w: 1701, h: 951 });
  assert.equal(result.bytes, 1701 * 951 * 4);
  assert.equal(result.odd, 0);
  assert(result.share > 0.002 && result.share < 0.05, `only the arrows changed pixels: ${result.share}`);
  assert.deepEqual(result.middle, [0x23, 0x74, 0xe1], "settled middle is painted in the chosen colour");
  await page.close();
  return `arrows at ${dpr * 100}%`;
}

async function otherTools(dpr) {
  const { page, drag, calls } = await overlay(dpr);
  const pick = (name) => page.getByRole("button", { name, exact: true }).click();
  await drag([100, 100], [2100, 1200]);

  await pick("Rectangle");
  await drag([300, 200], [700, 420]);
  await pick("Highlighter");
  await drag([800, 300], [1300, 320]);
  await pick("Pixelate");
  await drag([1403, 205], [1799, 455]);
  let list = await objects(page);
  assert.deepEqual(list.map((o) => o.type), ["rect", "highlight", "pixelate"]);
  assert.deepEqual([list[0].x, list[0].y, list[0].w, list[0].h], [300, 200, 401, 221]);
  assert.notEqual(list[0].color, list[1].color, "the highlighter has its own colour");

  // Typing: capture keys belong to the text.
  await pick("Text");
  await page.mouse.click(400 / dpr, 700 / dpr);
  const box = page.getByTestId("text");
  await page.keyboard.type("Hello مرحبا 123");
  await page.keyboard.press("Enter");
  await page.keyboard.type("abc");
  await page.keyboard.press("Control+s");
  await page.keyboard.press("Home");
  await page.keyboard.press("Delete");
  await page.keyboard.type("z");
  await page.keyboard.press("Control+z");
  await page.keyboard.press("Control+y");
  assert.equal(await box.inputValue(), "Hello مرحبا 123\nzbc");
  await page.keyboard.press("Escape"); // ends typing only
  assert.equal(await box.count(), 0);
  assert.equal((await calls("save")).length + (await calls("copy")).length + (await calls("cancel")).length, 0);
  assert.equal((await objects(page)).length, 4);

  // Arabic starts at the click and grows to the left. The toolbar changes it while typing.
  await page.mouse.click(1800 / dpr, 700 / dpr);
  await page.keyboard.type("السلام عليكم، Uni Snap (نسخة 2)");
  assert.equal(await box.getAttribute("dir"), "rtl");
  await page.getByRole("radio").nth(3).click();
  assert.equal(await box.count(), 1);
  // The letters must not move when typing ends: the editor and the canvas have to agree.
  const area = { x: 1000 / dpr, y: 640 / dpr, width: 820 / dpr, height: 120 / dpr };
  const ink = (png) => page.evaluate(async (b64) => {
    const img = await createImageBitmap(await (await fetch("data:image/png;base64," + b64)).blob());
    const c = new OffscreenCanvas(img.width, img.height).getContext("2d");
    c.drawImage(img, 0, 0);
    const { data } = c.getImageData(0, 0, img.width, img.height);
    let [x0, y0, x1, y1, n] = [1e9, 1e9, -1, -1, 0];
    for (let i = 0; i < data.length; i += 4)
      if (Math.abs(data[i] - 0x23) + Math.abs(data[i + 1] - 0x74) + Math.abs(data[i + 2] - 0xe1) < 12) {
        const [x, y] = [(i / 4) % img.width, Math.floor(i / 4 / img.width)];
        [x0, y0, x1, y1, n] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y), n + 1];
      }
    return { box: [x0, y0, x1, y1], n };
  }, png.toString("base64"));
  await page.evaluate(() => (document.querySelector('[data-testid="text"]').style.caretColor = "transparent"));
  const typing = await ink(await page.screenshot({ clip: area }));
  if (shots) await page.screenshot({ path: `${shots}/typing-${dpr * 100}.png` });
  await page.mouse.click(1200 / dpr, 900 / dpr); // ends typing, starts nothing new
  assert.equal(await box.count(), 0);
  list = await objects(page);
  assert.equal(list.length, 5);
  close(list[4], { x: 1800, y: list[4].y }, "Arabic text starts at the click");
  await pick("Rectangle"); // clears the dashed outline
  await page.waitForTimeout(150);
  const drawn = await ink(await page.screenshot({ clip: area }));
  assert(typing.n > 200 && drawn.n > 200, JSON.stringify({ typing, drawn }));
  for (let i = 0; i < 4; i++) assert(Math.abs(typing.box[i] - drawn.box[i]) <= 2, `text moved: ${JSON.stringify({ typing, drawn })}`);

  // Double click edits; emptying a text removes it.
  await pick("Select and move");
  await page.mouse.dblclick(1700 / dpr, 700 / dpr);
  await box.waitFor();
  await page.keyboard.press("Control+a");
  await page.keyboard.press("Delete");
  await page.keyboard.press("Escape");
  assert.equal((await objects(page)).length, 4);
  await page.keyboard.press("Control+z");
  assert.equal((await objects(page)).length, 5);
  if (shots) await page.screenshot({ path: `${shots}/tools-${dpr * 100}.png` });

  // The export: flat opaque blocks, a crisp rectangle, and the same pixels as the screen.
  await page.mouse.click(1950 / dpr, 1100 / dpr);
  await page.keyboard.press("Control+s");
  await page.waitForFunction(() => window.snap.calls.some((x) => x.name === "save"));
  const seen = (await page.screenshot({ scale: "device" })).toString("base64");
  const bad = await page.evaluate(async (b64) => {
    const { rect, image } = window.snap.calls.find((x) => x.name === "save");
    const list = window.snap.editor.getState().history.present;
    const at = (X, Y) => { const i = ((Y - rect.y) * rect.w + X - rect.x) * 4; return [image[i], image[i + 1], image[i + 2], image[i + 3]]; };
    const original = (X, Y) => [X & 255, Y & 255, ((X >> 8) << 4) | (Y >> 8), 255];
    const problems = [];
    const p = list[2];
    const block = Math.round(p.width);
    for (let y = 0; y < p.h; y++)
      for (let x = 0; x < p.w; x++)
        if (String(at(p.x + x, p.y + y)) !== String(at(p.x + x - (x % block), p.y + y - (y % block)))) return ["a block is not flat at " + [x, y]];
    if (String(at(p.x - 1, p.y + 5)) !== String(original(p.x - 1, p.y + 5))) problems.push("pixelation leaks out");
    const r = list[0];
    for (const [x, y, inside] of [[r.x, r.y + 90, true], [r.x + r.w - 1, r.y + 90, true], [r.x - 1, r.y + 90, false], [r.x + 100, r.y + 100, false]])
      if ((String(at(x, y)) !== String(original(x, y))) !== inside) problems.push("rectangle line at " + [x, y]);
    const img = await createImageBitmap(await (await fetch("data:image/png;base64," + b64)).blob());
    const c = new OffscreenCanvas(img.width, img.height).getContext("2d", { willReadFrequently: true });
    c.drawImage(img, 0, 0);
    const { data } = c.getImageData(0, 0, img.width, img.height);
    let far = 0;
    for (let Y = 180; Y < 1100; Y++)
      for (let X = 180; X < 2000; X++) {
        const [a, i] = [((Y - rect.y) * rect.w + X - rect.x) * 4, (Y * img.width + X) * 4];
        if (Math.max(Math.abs(image[a] - data[i]), Math.abs(image[a + 1] - data[i + 1]), Math.abs(image[a + 2] - data[i + 2])) > 3) far++;
      }
    if (far) problems.push(`${far} pixels differ from the screen`);
    return problems;
  }, seen);
  assert.deepEqual(bad, []);
  await page.close();
  return `text, rectangle, highlighter, pixelate at ${dpr * 100}%`;
}

async function reducedMotion() {
  const { page, drag } = await overlay(1, "en", [1200, 800], { reducedMotion: "reduce" });
  await drag([50, 50], [1100, 700]);
  await page.getByRole("button", { name: "Arrow" }).click();
  await drag([200, 300], [600, 300]);
  await page.waitForTimeout(100);
  await countFrames(page);
  await page.waitForTimeout(300);
  assert.equal(await frames(page), 0);
  await page.close();
  return "reduced motion has no spring";
}

/** Runs alone: its timing matters. */
async function manyArrows() {
  const { page, drag } = await overlay(1.5, "en", [3840, 2160]);
  await drag([20, 20], [3800, 2000]);
  await page.getByRole("button", { name: "Arrow" }).click();
  for (let i = 0; i < 30; i++) {
    const [x, y] = [100 + (i % 6) * 600, 150 + Math.floor(i / 6) * 330];
    await page.evaluate(([x, y, i]) => window.snap.editor.getState().commit({ id: 1000 + i, type: "arrow", color: "#e5342b", width: 12, start: { x, y }, tip: { x: x + 450, y: y + 150 }, bend: { along: 0.5, across: -0.18 } }), [x, y, i]);
  }
  if (shots) await page.screenshot({ path: `${shots}/many.png` });
  const o = (await objects(page))[29];
  await page.mouse.move(o.tip.x / 1.5, o.tip.y / 1.5);
  await page.mouse.down();
  // Time spent in the app's own code per frame. This machine has no GPU, so real frame rates are not measured here.
  const took = await page.evaluate(async () => {
    const real = window.requestAnimationFrame;
    const times = [];
    window.requestAnimationFrame = (f) => real((t) => { const a = performance.now(); f(t); times.push(performance.now() - a); });
    const root = document.querySelector("#root > div");
    for (let i = 0; i < 120; i++) {
      const a = performance.now();
      root.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, clientX: 1200 + i * 5, clientY: 700 + 200 * Math.sin(i / 9) }));
      times.push(performance.now() - a);
      await new Promise(real);
    }
    times.sort((x, y) => x - y);
    return { median: times[times.length >> 1], p95: times[Math.floor(times.length * 0.95)] };
  });
  await page.mouse.up();
  assert(took.p95 < 4, `too slow: ${JSON.stringify(took)}`);
  await page.close();
  return `30 arrows on 4K: ${took.median.toFixed(2)} ms per step, 95% under ${took.p95.toFixed(2)} ms (script time)`;
}

async function settingsWindow() {
  for (const lang of ["en", "ar"]) {
    // One context, like the app: every window shares its storage.
    const context = await browser.newContext({ viewport: { width: 620, height: 680 }, deviceScaleFactor: 2 });
    await context.addInitScript((l) => localStorage.getItem("unisnap.lang") ?? localStorage.setItem("unisnap.lang", JSON.stringify(l)), lang);
    const capture = await context.newPage();
    await capture.goto(url + "?view=overlay&main");
    const page = await context.newPage();
    await page.goto(url);
    const change = page.getByRole("button", { name: /^(Change|تغيير)$/ });
    await change.click();
    await page.keyboard.press("k");
    await page.getByRole("alert").waitFor();
    await page.keyboard.press("Control+Shift+K");
    await page.waitForFunction(() => document.querySelector('[data-testid="keys"]')?.textContent === "CtrlShiftK");
    await change.click();
    await page.keyboard.press("Control+Alt+t");
    await page.getByRole("alert").waitFor();
    assert.match(await page.getByRole("alert").textContent(), /Ctrl\+Alt\+T/);
    assert.equal(await page.getByTestId("keys").textContent(), "CtrlShiftK");
    if (shots) await page.screenshot({ path: `${shots}/settings-${lang}.png` });

    const start = page.getByRole("switch", { name: /^(Start with Windows|التشغيل مع ويندوز)$/ });
    assert.equal(await start.getAttribute("aria-checked"), "true");
    await start.click();
    await page.waitForFunction(() => document.querySelector('[role="switch"]').getAttribute("aria-checked") === "false");

    // Theme and language reach the overlay page at once, and the tray is told.
    await page.getByText(/^(Dark|داكن)$/).click();
    await capture.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    const other = lang === "en" ? "ar" : "en";
    await page.getByText(other === "ar" ? "العربية" : "English", { exact: true }).click();
    await capture.waitForFunction((l) => document.documentElement.lang === l, other);
    assert.equal(await page.evaluate(() => document.documentElement.dir), other === "ar" ? "rtl" : "ltr");
    assert.equal(await page.evaluate(() => window.snap.calls.findLast((c) => c.name === "language").lang), other);
    if (shots) await page.screenshot({ path: `${shots}/settings-dark-${other}.png` });

    // Nothing may use the network until the user turns updates on.
    const outside = [];
    context.on("request", (r) => new URL(r.url()).host !== new URL(url).host && !/^(data|blob):/.test(r.url()) && outside.push(r.url()));
    await page.waitForTimeout(4500); // the updater's own start-up delay is four seconds
    assert.deepEqual(outside, []);
    assert.equal(await page.getByRole("switch", { name: /every 6 hours|كل 6 ساعات/ }).getAttribute("aria-checked"), "false");
    await context.close();
  }
  return "settings window, live theme and language, no network by default";
}

async function arabic() {
  const { page, drag } = await overlay(1.5, "ar");
  await drag([400, 300], [1400, 900]);
  await page.getByRole("button", { name: "حفظ PNG" }).hover();
  await page.getByRole("tooltip").waitFor();
  if (shots) await page.screenshot({ path: `${shots}/overlay-ar.png` });
  await page.close();
  return "Arabic overlay";
}

try {
  for (const done of await Promise.all([...[1, 1.25, 1.5, 2].map(atScale), ...[1, 1.5].map(arrows), ...[1, 1.25, 2].map(otherTools), reducedMotion(), settingsWindow(), arabic()])) console.log("ok", done);
  console.log("ok", await manyArrows());
} finally {
  await browser.close();
  server.kill();
}

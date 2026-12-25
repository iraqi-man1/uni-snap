// Drives the overlay page in Chromium at every supported scale and checks it against real pixels.
// Needs Playwright on this machine. Run: npm run check:overlay   (add a folder to keep screenshots)
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const { chromium } = createRequire(import.meta.url)("playwright");
const shots = process.argv[2];
const url = "http://localhost:1440/";
const server = spawn(process.execPath, ["node_modules/vite/bin/vite.js"], { stdio: "ignore" });
for (let i = 0; !(await fetch(url).catch(() => null)); i++) {
  assert(i < 100, "vite did not start");
  await new Promise((r) => setTimeout(r, 100));
}

const browser = await chromium.launch();
async function overlay(dpr, lang = "en") {
  // The same 2400 x 1440 monitor, as Windows would show it at this scale.
  const page = await browser.newPage({ viewport: { width: 2400 / dpr, height: 1440 / dpr }, deviceScaleFactor: dpr });
  await page.addInitScript((l) => localStorage.setItem("unisnap.lang", JSON.stringify(l)), lang);
  await page.goto(url + "?view=overlay");
  await page.waitForFunction(() => window.snap?.calls.some((c) => c.name === "ready"));
  const calls = (name) => page.evaluate((n) => window.snap.calls.filter((c) => c.name === n), name);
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
  assert.equal(await page.locator("canvas").isVisible(), false);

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

async function shortcutWindow() {
  for (const lang of ["en", "ar"]) {
    const page = await browser.newPage({ viewport: { width: 520, height: 400 }, deviceScaleFactor: 2 });
    await page.addInitScript((l) => localStorage.setItem("unisnap.lang", JSON.stringify(l)), lang);
    await page.goto(url);
    const change = page.getByRole("button", { name: /Change|تغيير/ });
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
    if (shots) await page.screenshot({ path: `${shots}/shortcut-${lang}.png` });
    await page.close();
  }
  return "shortcut window";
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
  for (const done of await Promise.all([...[1, 1.25, 1.5, 2].map(atScale), shortcutWindow(), arabic()])) console.log("ok", done);
} finally {
  await browser.close();
  server.kill();
}

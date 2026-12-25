// Renders the app mark to PNGs with the pre-installed Chromium (Playwright). No extra packages.
// Reads BRANDING/brand.json:  { "name": "My App", "tagline": "...", "taglineAr": "...",
//                               "bg": ["#06140d", "#12321f"], "accent": "#f0c674" }
// Writes docs/assets/icon.png (512), icon-1024.png and social-preview.png (1280x640).
// Then, for every installer size: npx tauri icon docs/assets/icon-1024.png
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const { chromium } = createRequire(import.meta.url)("playwright");
const brand = JSON.parse(readFileSync("BRANDING/brand.json", "utf8"));
const svg = readFileSync(brand.mark ?? "public/app-mark.svg", "utf8");
const [c1, c2] = brand.bg ?? ["#111", "#333"];
const accent = brand.accent ?? "#f0c674";

const browser = await chromium.launch();
const page = await browser.newPage({ deviceScaleFactor: 1 });

async function shot(html, w, h, path) {
  await page.setViewportSize({ width: w, height: h });
  await page.setContent(`<html><body style="margin:0;background:transparent">${html}</body></html>`);
  await page.screenshot({ path, omitBackground: true, clip: { x: 0, y: 0, width: w, height: h } });
}
const icon = (s) => svg.replace("<svg ", `<svg width="${s}" height="${s}" style="display:block" `);

await shot(icon(1024), 1024, 1024, "docs/assets/icon-1024.png");
await shot(icon(512), 512, 512, "docs/assets/icon.png");
await shot(
  `<div style="width:1280px;height:640px;display:flex;align-items:center;gap:56px;padding:0 110px;box-sizing:border-box;
    background:radial-gradient(circle at 22% 30%,${c1}55,transparent 55%),linear-gradient(135deg,${c1},${c2})">
    ${icon(340)}
    <div style="color:#fff">
      <div style="font:700 92px/1.05 system-ui,sans-serif">${brand.name}</div>
      <div style="margin-top:14px;width:120px;height:4px;border-radius:4px;background:${accent}"></div>
      <div style="margin-top:26px;font:500 30px system-ui,sans-serif;color:#dde7e1">${brand.tagline ?? ""}</div>
      <div dir="rtl" style="margin-top:10px;font-size:32px;font-weight:700;color:${accent}">${brand.taglineAr ?? ""}</div>
    </div></div>`,
  1280, 640, "docs/assets/social-preview.png",
);
await browser.close();
console.log("rendered docs/assets/icon.png, icon-1024.png and social-preview.png");

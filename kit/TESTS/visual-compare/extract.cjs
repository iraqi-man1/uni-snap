const { chromium } = require('playwright');
const fs = require('fs');
const [,, url, out, theme] = process.argv;
const PROPS = ['display','position','box-sizing','width','height','padding-top','padding-right','padding-bottom','padding-left',
 'margin-top','margin-right','margin-bottom','margin-left','gap','row-gap','column-gap','font-family','font-size','font-weight',
 'line-height','letter-spacing','color','background-color','border-top-width','border-right-width','border-bottom-width','border-left-width',
 'border-top-color','border-top-style','border-top-left-radius','box-shadow','opacity','text-align','align-items','justify-content','flex-direction'];
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, locale: 'ar' });
  await p.goto(url, { waitUntil: 'networkidle' });
  await p.addStyleTag({ content: '*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}' });
  if (theme) await p.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
  await p.evaluate(() => document.fonts.ready);
  await p.waitForTimeout(400);
  const data = await p.evaluate((PROPS) => {
    const out = {};
    for (const sec of document.querySelectorAll('[data-spec]')) {
      const base = sec.getBoundingClientRect();
      const list = [];
      const walk = (el, depth) => {
        const cs = getComputedStyle(el); const r = el.getBoundingClientRect();
        const st = {};
        for (const k of PROPS) st[k] = cs.getPropertyValue(k).trim();
        list.push({ tag: el.tagName.toLowerCase(), depth, x: +(r.left - base.left).toFixed(2), y: +(r.top - base.top).toFixed(2), w: +r.width.toFixed(2), h: +r.height.toFixed(2), text: (el.childNodes.length === 1 && el.firstChild.nodeType === 3) ? el.textContent.trim().slice(0, 30) : '', st });
        for (const c of el.children) walk(c, depth + 1);
      };
      for (const c of sec.children) walk(c, 0);
      out[sec.dataset.spec] = list;
    }
    return out;
  }, PROPS);
  // rgb(...) -> #hex
  const toHex = (v) => v.replace(/rgba?\(([^)]+)\)/g, (m, inner) => {
    const parts = inner.split(/[ ,\/]+/).filter(Boolean).map(Number);
    const [r, g, bb, a] = parts;
    const h = (n) => Math.round(n).toString(16).padStart(2, '0');
    if (a !== undefined && a < 1) return `#${h(r)}${h(g)}${h(bb)}${h(a * 255)}`;
    return `#${h(r)}${h(g)}${h(bb)}`;
  });
  for (const k of Object.keys(data)) for (const e of data[k]) for (const s of Object.keys(e.st)) e.st[s] = toHex(e.st[s]);
  fs.writeFileSync(out, JSON.stringify(data, null, 1));
  console.log(out, Object.keys(data).map(k => `${k}:${data[k].length}`).join(' '));
  await b.close();
})().catch(e => { console.error(e); process.exit(1); });

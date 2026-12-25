// Hover and keyboard-focus states of every interactive element in the spec sections.
const { chromium } = require('playwright');
const fs = require('fs');
const [,, url, out, theme] = process.argv;
const PROPS = ['background-color','color','border-top-color','box-shadow','outline-color','outline-style','outline-width','opacity','transform','filter','text-decoration-line','cursor'];
const SEL = 'button,input,textarea,select,[role=switch],[role=checkbox],[role=radio],[role=slider],[role=spinbutton],[role=combobox],[role=radiogroup] button';
(async () => {
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1, locale: 'ar' });
  await p.goto(url, { waitUntil: 'networkidle' });
  await p.addStyleTag({ content: '*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}' });
  if (theme) await p.evaluate((t) => { document.documentElement.dataset.theme = t; }, theme);
  await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(300);
  const n = await p.evaluate((SEL) => document.querySelectorAll('[data-spec] ' + SEL.split(',').join(', [data-spec] ')).length, SEL);
  const read = (idx) => p.evaluate(([idx, PROPS, SEL]) => {
    const els = [...document.querySelectorAll('[data-spec] ' + SEL.split(',').join(', [data-spec] '))];
    const el = els[idx]; const cs = getComputedStyle(el);
    const o = {}; for (const k of PROPS) o[k] = cs.getPropertyValue(k).trim();
    o.label = el.tagName + ':' + (el.textContent || el.getAttribute('aria-label') || el.placeholder || '').trim().slice(0, 20);
    return o;
  }, [idx, PROPS, SEL]);
  const res = { hover: [], focus: [] };
  for (let i = 0; i < n; i++) {
    await p.evaluate(([idx, SEL]) => { const els = [...document.querySelectorAll('[data-spec] ' + SEL.split(',').join(', [data-spec] '))]; els[idx].scrollIntoView({ block: 'center' }); }, [i, SEL]);
    const box = await p.evaluate(([idx, SEL]) => { const r = [...document.querySelectorAll('[data-spec] ' + SEL.split(',').join(', [data-spec] '))][idx].getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; }, [i, SEL]);
    await p.mouse.move(box.x, box.y); await p.waitForTimeout(30);
    res.hover.push(await read(i));
    await p.mouse.move(0, 0); await p.waitForTimeout(30);
  }
  // keyboard focus: Tab from the top of the page
  await p.evaluate(() => { document.activeElement && document.activeElement.blur(); window.scrollTo(0, 0); });
  for (let i = 0; i < n; i++) {
    await p.keyboard.press('Tab'); await p.waitForTimeout(20);
    const idx = await p.evaluate((SEL) => { const els = [...document.querySelectorAll('[data-spec] ' + SEL.split(',').join(', [data-spec] '))]; return els.indexOf(document.activeElement); }, SEL);
    if (idx >= 0) res.focus.push({ idx, ...(await read(idx)) });
  }
  fs.writeFileSync(out, JSON.stringify(res, null, 1));
  console.log(out, 'hover', res.hover.length, 'focus', res.focus.length, 'of', n);
  await b.close();
})().catch(e => { console.error(e); process.exit(1); });

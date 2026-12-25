// Structure-independent check: every visible box (size > 0) must have a counterpart at the same position and size,
// with the same colour, background and border. Prints the boxes that have no counterpart on the other side.
const fs = require('fs');
const [,, fa, fb] = process.argv;
const load = (f) => Object.values(JSON.parse(fs.readFileSync(f))).flat().filter((e) => e.w > 0 && e.h > 0);
const A = load(fa), B = load(fb);
const sig = (e) => `${Math.round(e.x)}|${Math.round(e.y)}|${e.w.toFixed(1)}|${e.h.toFixed(1)}`;
const count = (arr) => { const m = new Map(); for (const e of arr) m.set(sig(e), (m.get(sig(e)) ?? 0) + 1); return m; };
const ma = count(A), mb = count(B);
const onlyA = [...ma].filter(([k, n]) => (mb.get(k) ?? 0) < n).map(([k]) => k);
const onlyB = [...mb].filter(([k, n]) => (ma.get(k) ?? 0) < n).map(([k]) => k);
let styleDiff = 0;
for (const a of A) {
  const b = B.find((x) => sig(x) === sig(a) && !x._used);
  if (!b) continue; b._used = true;
  for (const k of ['background-color', 'color', 'border-top-color', 'border-top-width', 'border-top-left-radius', 'box-shadow', 'opacity']) if (a.st[k] !== b.st[k]) { styleDiff++; if (styleDiff < 15) console.log(`box ${sig(a)} ${k}: ${a.st[k]} vs ${b.st[k]}`); }
}
console.log(`boxes UA ${A.length}, kit ${B.length}; without counterpart: UA ${onlyA.length}, kit ${onlyB.length}; style diffs on matched boxes: ${styleDiff}`);
if (onlyA.length) console.log('only UA:', onlyA.slice(0, 12).join('  '));
if (onlyB.length) console.log('only kit:', onlyB.slice(0, 12).join('  '));

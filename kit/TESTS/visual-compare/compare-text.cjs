// Matches elements by their text (not by DOM index), so different DOM structure can still be compared by
// position, size and computed style. Prints every label whose box or style differs.
const fs = require('fs');
const [,, fa, fb] = process.argv;
const load = (f) => { const o = JSON.parse(fs.readFileSync(f)); return Object.values(o).flat(); };
const A = load(fa).filter((e) => e.text), B = load(fb).filter((e) => e.text);
const key = (arr) => { const m = new Map(); for (const e of arr) { const k = e.text; const n = m.get(k) ?? 0; m.set(k, n + 1); e._k = `${k}#${n}`; } return arr; };
key(A); key(B);
const bm = new Map(B.map((e) => [e._k, e]));
let diffs = 0; const missing = [];
for (const a of A) {
  const b = bm.get(a._k);
  if (!b) { missing.push(a._k); continue; }
  for (const k of ['w', 'h']) if (Math.abs(a[k] - b[k]) > 0.5) { console.log(`"${a.text}" ${k}: ${a[k]} vs ${b[k]}`); diffs++; }
  for (const k of Object.keys(a.st)) if (a.st[k] !== b.st[k]) { console.log(`"${a.text}" ${k}: ${a.st[k]} vs ${b.st[k]}`); diffs++; }
}
console.log('only in UniArchive:', missing.join(' | ') || '-');
console.log('only in kit:', [...bm.keys()].filter((k) => !A.some((a) => a._k === k)).join(' | ') || '-');
console.log('style/size diffs on shared labels:', diffs);

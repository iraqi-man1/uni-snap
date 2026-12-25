const fs = require("fs");
function load(f){const o=JSON.parse(fs.readFileSync(f));if(!Object.keys(o).length){console.error("EMPTY FILE: "+f);process.exit(2)}return o}
const A = load(process.argv[2]), B = load(process.argv[3]);
let diffs = 0; const rows = [];
for (const sec of Object.keys(A)) {
  const a = A[sec], b = B[sec] || [];
  if (a.length !== b.length) { rows.push(`[${sec}] element count ${a.length} vs ${b.length}`); diffs++; }
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    const x = a[i], y = b[i];
    if (x.tag !== y.tag || x.depth !== y.depth) { rows.push(`[${sec}#${i}] tree ${x.tag}@${x.depth} vs ${y.tag}@${y.depth}`); diffs++; continue; }
    for (const k of ['x','y','w','h']) if (Math.abs(x[k] - y[k]) > 0.5) { rows.push(`[${sec}#${i} ${x.tag} "${x.text}"] ${k}: ${x[k]} vs ${y[k]}`); diffs++; }
    for (const k of Object.keys(x.st)) if (x.st[k] !== y.st[k]) { rows.push(`[${sec}#${i} ${x.tag} "${x.text}"] ${k}: ${x.st[k]} vs ${y.st[k]}`); diffs++; }
  }
}
console.log(rows.join('\n') || 'no differences');
console.log(`\nTOTAL DIFFERENCES: ${diffs}`);

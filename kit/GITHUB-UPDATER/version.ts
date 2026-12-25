/** Compare dotted versions: 1 if a > b, -1 if a < b, 0 if equal. */
export function cmpVersion(a: string, b: string) {
  const pa = a.replace(/^v/, "").split(/[.-]/).map((x) => parseInt(x) || 0);
  const pb = b.replace(/^v/, "").split(/[.-]/).map((x) => parseInt(x) || 0);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d) return d > 0 ? 1 : -1;
  }
  return 0;
}

/** Notes are the release body above the `<!-- install -->` marker. */
export function notesOf(body: string) {
  return (body ?? "").split("<!-- install -->")[0].trim();
}

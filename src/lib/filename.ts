const two = (n: number) => String(n).padStart(2, "0");

/** "Uni Snap 2026-01-31 14.05.09.png": sorts by time and is valid on Windows. */
export function defaultFileName(d: Date): string {
  const day = [d.getFullYear(), two(d.getMonth() + 1), two(d.getDate())].join("-");
  return `Uni Snap ${day} ${[d.getHours(), d.getMinutes(), d.getSeconds()].map(two).join(".")}.png`;
}

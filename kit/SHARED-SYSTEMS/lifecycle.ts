/** Opening splash (see BRANDING/splash.html). It fades out once the first screen is ready, never before 1.5 s. */
const splashStart = performance.now();

export function hideSplash() {
  const el = document.getElementById("splash");
  if (!el || el.classList.contains("gone")) return;
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      const wait = Math.max(0, 1500 - (performance.now() - splashStart));
      const go = () => {
        el.classList.add("gone");
        setTimeout(() => el.remove(), 450);
      };
      setTimeout(() => (document.fonts?.ready ?? Promise.resolve()).then(go, go), wait);
    }),
  );
}

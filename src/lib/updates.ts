/** Connects the Blueprint's updater to an app that lives in the tray. */
import { scheduleAutoCheck, useUpdates } from "@blueprint/updater/updater";
import { native } from "./native";

const HOUR = 60 * 60 * 1000;

/** Tells the tray menu whether a newer version is known. */
export function reportUpdates() {
  const report = () => void native.updateWaiting(useUpdates.getState().available !== null);
  report();
  useUpdates.subscribe((now, before) => now.available !== before.available && report());
}

/**
 * The updater itself checks once after a start. A tray app runs for days, so it is asked again every
 * hour. It does nothing unless the user turned automatic checks on and six hours have passed.
 */
export function keepChecking() {
  scheduleAutoCheck();
  setInterval(scheduleAutoCheck, HOUR);
}

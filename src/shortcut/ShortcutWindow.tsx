/** Shows the capture hotkey and records a new one. Phase 4 turns this window into the full settings. */
import { useCallback, useEffect, useState } from "react";
import { Keyboard } from "lucide-react";
import { Badge } from "@blueprint/ui/badge";
import { Button } from "@blueprint/ui/button";
import { Card, CardBody, CardHeader } from "@blueprint/ui/card";
import { useT } from "@blueprint/shared/i18n";
import { hotkeyFrom, hotkeyLabels } from "../lib/hotkey";
import { native, type HotkeyState } from "../lib/native";

export function ShortcutWindow() {
  const t = useT();
  const [state, setState] = useState<HotkeyState | null>(null);
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => void native.hotkey().then(setState), []);

  const record = async () => {
    setError(null);
    await native.pauseHotkey();
    setRecording(true);
  };

  const stop = useCallback(async () => {
    setRecording(false);
    setState(await native.resumeHotkey());
  }, []);

  useEffect(() => {
    if (!recording) return;
    let saving = false;
    const onKey = async (e: KeyboardEvent) => {
      // Windows reports Print Screen only when the key is released.
      if (e.type === "keyup" && e.code !== "PrintScreen") return;
      e.preventDefault();
      if (e.repeat || saving) return;
      if (e.code === "Escape") return void stop();
      const keys = hotkeyFrom(e);
      if (!keys) return;
      if (keys === "invalid") return setError(t("hotkey.invalid"));
      saving = true;
      try {
        setState(await native.setHotkey(keys));
        setError(null);
        setRecording(false);
      } catch (err) {
        const taken = String(err) === "taken";
        setError(taken ? t("hotkey.taken", { k: hotkeyLabels(keys).join("+") }) : t("hotkey.failed", { e: String(err) }));
        await stop();
      }
    };
    const onBlur = () => void stop();
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
      window.removeEventListener("blur", onBlur);
    };
  }, [recording, stop, t]);

  if (!state) return null;
  const message = error ?? (!state.active && !recording ? t("hotkey.taken", { k: hotkeyLabels(state.keys).join("+") }) : null);
  return (
    <main className="u-page p-6">
      <Card>
        <CardHeader
          icon={<Keyboard />}
          title={t("hotkey.title")}
          description={t("hotkey.body")}
          actions={!recording && <Badge tone={state.active ? "success" : "danger"}>{t(state.active ? "hotkey.ready" : "hotkey.off")}</Badge>}
        />
        <CardBody className="flex items-center justify-between gap-4">
          {recording ? (
            <p role="status" className="text-accent-strong">
              {t("hotkey.press")} <span className="text-muted">{t("hotkey.pressHint")}</span>
            </p>
          ) : (
            <div dir="ltr" data-testid="keys" className="flex items-center gap-1.5">
              {hotkeyLabels(state.keys).map((k) => <kbd key={k}>{k}</kbd>)}
            </div>
          )}
          {recording
            ? <Button onClick={() => void stop()}>{t("common.cancel")}</Button>
            : <Button variant="primary" onClick={() => void record()}>{t("hotkey.change")}</Button>}
        </CardBody>
        {message && <p role="alert" className="mx-5 mb-5 rounded-md bg-danger-soft px-3 py-2 text-[13px] text-danger">{message}</p>}
      </Card>
    </main>
  );
}

/** The settings window: hotkey, language, theme and updates, built from Blueprint parts. */
import { useEffect, useState } from "react";
import { Settings2 } from "lucide-react";
import { TitleBar } from "@blueprint/nav/Nav";
import { usePrefs } from "@blueprint/settings/prefs";
import { kit } from "@blueprint/shared/config";
import { useT } from "@blueprint/shared/i18n";
import { Toaster, TooltipLayer } from "@blueprint/shared/overlays";
import { toast } from "@blueprint/shared/services";
import type { Lang, Theme } from "@blueprint/themes/theme";
import { Card, CardBody, CardHeader } from "@blueprint/ui/card";
import { Row } from "@blueprint/ui/stepper";
import { Segmented, Switch } from "@blueprint/ui/toggles";
import { UpdatesPanel } from "@blueprint/updater/UpdatesPanel";
import { native } from "../lib/native";
import { HotkeyCard } from "./HotkeyCard";

const THEMES: Theme[] = ["light", "dark", "system"];

export function SettingsWindow() {
  const t = useT();
  const { lang, theme, set } = usePrefs();
  const changeLang = (v: Lang) => {
    set("lang", v);
    void native.setLanguage(v);
  };
  const [autostart, setAutostart] = useState<boolean | null>(null);
  useEffect(() => void native.autostart().then(setAutostart, () => {}), []);
  const changeAutostart = (on: boolean) =>
    native.setAutostart(on).then(setAutostart, (e) => void toast.error(t("settings.autostartFailed", { e: String(e) })));
  return (
    <div className="flex h-full flex-col">
      <TitleBar name={kit.appName[lang]} version={kit.appVersion} />
      <main className="min-h-0 flex-1 overflow-y-auto">
        <div className="u-page flex flex-col gap-5 p-6">
          <HotkeyCard />
          <Card>
            <CardHeader icon={<Settings2 />} title={t("settings.general")} />
            <CardBody className="grid gap-5">
              <Row label={t("settings.language")}>
                <Segmented<Lang> value={lang} onChange={changeLang} options={[{ value: "ar", label: "العربية" }, { value: "en", label: "English" }]} />
              </Row>
              <Row label={t("settings.theme")}>
                <Segmented<Theme> value={theme} onChange={(v) => set("theme", v)} options={THEMES.map((value) => ({ value, label: t(`settings.theme.${value}`) }))} />
              </Row>
              {autostart !== null && <Switch checked={autostart} onChange={(v) => void changeAutostart(v)} label={t("settings.autostart")} />}
            </CardBody>
          </Card>
          <UpdatesPanel />
          <p className="text-[12.5px] text-muted">{t("settings.privacy")}</p>
        </div>
      </main>
      <Toaster />
      <TooltipLayer />
    </div>
  );
}

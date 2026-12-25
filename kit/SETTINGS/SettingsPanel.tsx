import { ChevronDown, ChevronUp, Eye, EyeOff } from "lucide-react";
import { useT, registerMessages } from "@blueprint/shared/i18n";
import { usePrefs, ZOOM_STEPS, type NavPosition, type NavSize } from "./prefs";
import { getAccentPresets, type Backdrop, type Density, type Lang, type MotionPref, type NavTone, type Theme } from "@blueprint/themes/theme";
import { moveNavigation } from "@blueprint/nav/shell";
import { Card, CardBody, CardHeader } from "@blueprint/ui/card";
import { Segmented, Slider, Switch } from "@blueprint/ui/toggles";
import { Swatches } from "@blueprint/ui/swatches";
import { Button } from "@blueprint/ui/button";
import { Select } from "@blueprint/ui/select";
import { UpdatesPanel } from "@blueprint/updater/UpdatesPanel";
import { useOverlay } from "@blueprint/shared/services";
import { Row } from "@blueprint/ui/stepper";
import type { NavGroup } from "@blueprint/nav/nav-model";

registerMessages("ar", {
  "settings.title": "الإعدادات",
  "settings.appearance": "المظهر",
  "settings.theme": "الوضع",
  "settings.themeLight": "فاتح",
  "settings.themeDark": "داكن",
  "settings.themeSystem": "تلقائي",
  "settings.accent": "لون التمييز",
  "settings.navTone": "لون الشريط",
  "settings.navDark": "داكن",
  "settings.navLight": "فاتح",
  "settings.navAccent": "لون التمييز",
  "settings.backdrop": "الخلفية",
  "settings.bgNone": "بدون",
  "settings.bgPaper": "ورق",
  "settings.bgDots": "نقاط",
  "settings.bgGradient": "تدرج",
  "settings.density": "الكثافة",
  "settings.densityComfortable": "مريح",
  "settings.densityMedium": "متوسط",
  "settings.densityCompact": "مضغوط",
  "settings.zoom": "حجم النص",
  "settings.motion": "الحركة",
  "settings.motionSystem": "حسب النظام",
  "settings.motionReduce": "تقليل الحركة",
  "settings.language": "اللغة",
  "settings.langAr": "العربية",
  "settings.langEn": "English",
  "settings.navigation": "شريط التنقل",
  "settings.position": "موضع الشريط",
  "posTop": "أعلى",
  "posStart": "جانب البداية",
  "posEnd": "جانب النهاية",
  "posBottom": "أسفل (رصيف)",
  "settings.size": "الحجم",
  "settings.sizeFull": "كامل",
  "settings.sizeMini": "أيقونات",
  "settings.sizeAuto": "إخفاء تلقائي",
  "settings.width": "عرض الشريط الجانبي",
  "settings.order": "ترتيب الصفحات وإخفاؤها",
  "settings.orderHint": "استخدم الأسهم لترتيب الصفحات، والعين لإخفائها. الصفحات المثبتة لا تُخفى.",
  "settings.moveUp": "نقل لأعلى",
  "settings.moveDown": "نقل لأسفل",
  "settings.show": "إظهار",
  "settings.hide": "إخفاء",
  "settings.pinned": "مثبتة",
  "settings.resetNav": "إعادة ضبط الشريط",
  "settings.shortcuts": "اختصارات لوحة المفاتيح",
  "settings.openShortcuts": "عرض الاختصارات",
  "settings.shortcutsHint": "{k} لعرض كل الاختصارات",
  "settings.updates": "التحديثات",
});
registerMessages("en", {
  "settings.title": "Settings",
  "settings.appearance": "Appearance",
  "settings.theme": "Mode",
  "settings.themeLight": "Light",
  "settings.themeDark": "Dark",
  "settings.themeSystem": "System",
  "settings.accent": "Accent colour",
  "settings.navTone": "Bar colour",
  "settings.navDark": "Dark",
  "settings.navLight": "Light",
  "settings.navAccent": "Accent",
  "settings.backdrop": "Background",
  "settings.bgNone": "None",
  "settings.bgPaper": "Paper",
  "settings.bgDots": "Dots",
  "settings.bgGradient": "Gradient",
  "settings.density": "Density",
  "settings.densityComfortable": "Comfortable",
  "settings.densityMedium": "Medium",
  "settings.densityCompact": "Compact",
  "settings.zoom": "Text size",
  "settings.motion": "Motion",
  "settings.motionSystem": "Follow system",
  "settings.motionReduce": "Reduce motion",
  "settings.language": "Language",
  "settings.langAr": "العربية",
  "settings.langEn": "English",
  "settings.navigation": "Navigation",
  "settings.position": "Bar position",
  "posTop": "Top",
  "posStart": "Start side",
  "posEnd": "End side",
  "posBottom": "Bottom dock",
  "settings.size": "Size",
  "settings.sizeFull": "Full",
  "settings.sizeMini": "Icons",
  "settings.sizeAuto": "Auto-hide",
  "settings.width": "Side bar width",
  "settings.order": "Page order and visibility",
  "settings.orderHint": "Use the arrows to reorder pages and the eye to hide them. Pinned pages cannot be hidden.",
  "settings.moveUp": "Move up",
  "settings.moveDown": "Move down",
  "settings.show": "Show",
  "settings.hide": "Hide",
  "settings.pinned": "Pinned",
  "settings.resetNav": "Reset navigation",
  "settings.shortcuts": "Keyboard shortcuts",
  "settings.openShortcuts": "Show shortcuts",
  "settings.shortcutsHint": "Press {k} to see every shortcut",
  "settings.updates": "Updates",
});

/**
 * The Settings page. Appearance, language, navigation layout, page order, text size, motion,
 * shortcuts and updates. `pages` are the app's navigation groups (unfiltered), so the user can
 * reorder and hide anything the app offers, except pinned items.
 */
export function SettingsPanel({ pages, onResetNav, shortcutKey = "?" }: {
  pages: NavGroup[];
  onResetNav?: () => void;
  shortcutKey?: string;
}) {
  const t = useT();
  const s = usePrefs();
  const nav = s.nav;
  const flat = pages.flatMap((g) => g.items.map((i) => ({ id: i.id, label: i.label, pinned: !!i.pinned })));
  // The order list: ids the user arranged first, then the rest in app order.
  const orderIds = [...nav.order.filter((id) => flat.some((f) => f.id === id)), ...flat.map((f) => f.id).filter((id) => !nav.order.includes(id))];
  const move = (id: string, dir: -1 | 1) => {
    const list = [...orderIds];
    const i = list.indexOf(id);
    const j = i + dir;
    if (j < 0 || j >= list.length) return;
    [list[i], list[j]] = [list[j], list[i]];
    s.setNav({ order: list });
  };
  const toggleHidden = (id: string) => {
    const hidden = nav.hidden.includes(id) ? nav.hidden.filter((x) => x !== id) : [...nav.hidden, id];
    s.setNav({ hidden });
  };

  const accents = getAccentPresets();
  const accentSwatch = accents.find((a) => a.id === s.accent)?.swatch ?? accents[0]?.swatch;

  return (
    <div className="flex flex-col gap-5">
      <h1 className="font-display text-[22px] font-bold">{t("settings.title")}</h1>

      <Card>
        <CardHeader title={t("settings.appearance")} />
        <CardBody className="grid gap-5">
          <Row label={t("settings.theme")}>
            <Segmented<Theme> value={s.theme} onChange={(v) => s.set("theme", v)} options={[
              { value: "light", label: t("settings.themeLight") },
              { value: "dark", label: t("settings.themeDark") },
              { value: "system", label: t("settings.themeSystem") },
            ]} />
          </Row>
          <Row label={t("settings.accent")}>
            <Swatches value={accentSwatch ?? ""} colors={accents.map((a) => a.swatch)} onChange={(c) => {
              const id = accents.find((a) => a.swatch === c)?.id;
              if (id) s.set("accent", id);
            }} />
          </Row>
          <Row label={t("settings.navTone")}>
            <Segmented<NavTone> value={s.navTone} onChange={(v) => s.set("navTone", v)} options={[
              { value: "dark", label: t("settings.navDark") },
              { value: "light", label: t("settings.navLight") },
              { value: "accent", label: t("settings.navAccent") },
            ]} />
          </Row>
          <Row label={t("settings.backdrop")}>
            <Select<Backdrop> value={s.backdrop} onChange={(v) => v && s.set("backdrop", v)} options={[
              { value: "none", label: t("settings.bgNone") },
              { value: "paper", label: t("settings.bgPaper") },
              { value: "dots", label: t("settings.bgDots") },
              { value: "gradient", label: t("settings.bgGradient") },
            ]} />
          </Row>
          <Row label={t("settings.density")}>
            <Segmented<Density> value={s.density} onChange={(v) => s.set("density", v)} options={[
              { value: "comfortable", label: t("settings.densityComfortable") },
              { value: "medium", label: t("settings.densityMedium") },
              { value: "compact", label: t("settings.densityCompact") },
            ]} />
          </Row>
          <Row label={`${t("settings.zoom")} · ${s.zoom}%`}>
            <Slider aria-label={t("settings.zoom")} value={s.zoom} min={ZOOM_STEPS[0]} max={ZOOM_STEPS[ZOOM_STEPS.length - 1]} step={10} onChange={(v) => s.set("zoom", v)} />
          </Row>
          <Row label={t("settings.motion")}>
            <Segmented<MotionPref> value={s.motion} onChange={(v) => s.set("motion", v)} options={[
              { value: "system", label: t("settings.motionSystem") },
              { value: "reduce", label: t("settings.motionReduce") },
            ]} />
          </Row>
          <Row label={t("settings.updates")}>
            <Switch checked={s.autoUpdate} onChange={(v) => s.set("autoUpdate", v)} label={t("upd.auto")} />
          </Row>
          <Row label={t("settings.language")}>
            <Segmented<Lang> value={s.lang} onChange={(v) => s.set("lang", v)} options={[
              { value: "ar", label: t("settings.langAr") },
              { value: "en", label: t("settings.langEn") },
            ]} />
          </Row>
        </CardBody>
      </Card>

      <Card>
        <CardHeader title={t("settings.navigation")} actions={onResetNav && (
          <Button size="sm" variant="ghost" onClick={onResetNav}>{t("settings.resetNav")}</Button>
        )} />
        <CardBody className="grid gap-5">
          <Row label={t("settings.position")}>
            <Segmented<NavPosition> value={nav.position} onChange={(v) => moveNavigation({ position: v })} options={[
              { value: "top", label: t("posTop") },
              { value: "start", label: t("posStart") },
              { value: "end", label: t("posEnd") },
              { value: "bottom", label: t("posBottom") },
            ]} />
          </Row>
          <Row label={t("settings.size")}>
            <Segmented<NavSize> value={nav.size} onChange={(v) => moveNavigation({ size: v })} options={[
              { value: "full", label: t("settings.sizeFull") },
              { value: "mini", label: t("settings.sizeMini") },
              { value: "auto", label: t("settings.sizeAuto") },
            ]} />
          </Row>
          {nav.position === "start" || nav.position === "end" ? (
            <Row label={`${t("settings.width")} · ${nav.width}px`}>
              <Slider aria-label={t("settings.width")} value={nav.width} min={180} max={320} step={4} onChange={(v) => s.setNav({ width: v })} />
            </Row>
          ) : null}

          <div>
            <div className="mb-1 text-[13.5px] font-semibold">{t("settings.order")}</div>
            <p className="mb-3 text-[12.5px] text-muted">{t("settings.orderHint")}</p>
            <ul className="divide-y divide-border rounded-lg border border-border">
              {orderIds.map((id, i) => {
                const item = flat.find((f) => f.id === id)!;
                const hidden = nav.hidden.includes(id);
                return (
                  <li key={id} className="flex items-center gap-2 px-3 py-2">
                    <span className="min-w-0 flex-1 truncate text-[13.5px]" style={{ opacity: hidden ? 0.5 : 1 }}>{item.label}</span>
                    {item.pinned && <span className="text-[11px] text-muted">{t("settings.pinned")}</span>}
                    <Button size="icon" variant="ghost" aria-label={t("settings.moveUp")} disabled={i === 0} onClick={() => move(id, -1)}><ChevronUp /></Button>
                    <Button size="icon" variant="ghost" aria-label={t("settings.moveDown")} disabled={i === orderIds.length - 1} onClick={() => move(id, 1)}><ChevronDown /></Button>
                    <Button size="icon" variant="ghost" aria-label={hidden ? t("settings.show") : t("settings.hide")} disabled={item.pinned} onClick={() => toggleHidden(id)}>
                      {hidden ? <EyeOff /> : <Eye />}
                    </Button>
                  </li>
                );
              })}
            </ul>
          </div>
        </CardBody>
      </Card>

      <Card>
        <CardHeader title={t("settings.shortcuts")} actions={
          <Button size="sm" variant="secondary" onClick={() => useOverlay.getState().set({ shortcuts: true })}>{t("settings.openShortcuts")}</Button>
        } description={t("settings.shortcutsHint", { k: shortcutKey })} />
      </Card>

      <UpdatesPanel />
    </div>
  );
}

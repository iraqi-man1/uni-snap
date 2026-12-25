import { ArrowDownCircle, CheckCircle2, Download, RefreshCw, TriangleAlert } from "lucide-react";
import { kit } from "@blueprint/shared/config";
import { useT, fmtDate } from "@blueprint/shared/i18n";
import { isTauri } from "@blueprint/shared/native";
import { usePrefs } from "@blueprint/settings/prefs";
import { Button } from "@blueprint/ui/button";
import { Card, CardHeader, CardBody } from "@blueprint/ui/card";
import { Switch } from "@blueprint/ui/toggles";
import { cmpVersion } from "./version";
import { useUpdates } from "./updater";

/** The Updates page: versions, check, download with progress, verify, install. Drop it into any page. */
export function UpdatesPanel() {
  const t = useT();
  const lang = usePrefs((s) => s.lang);
  const s = useUpdates();
  const latest = s.releases[0];
  const newer = latest && cmpVersion(latest.version, kit.appVersion) > 0;
  const pct = s.download?.total ? Math.round((s.download.received / s.download.total) * 100) : 0;
  const autoUpdate = usePrefs((st) => st.autoUpdate);
  const set = usePrefs((st) => st.set);

  return (
    <div className="flex flex-col gap-5">
      <Card>
        <CardHeader title={t("upd.title")} icon={<RefreshCw />} actions={
          <Button variant="secondary" onClick={() => s.check(true)} loading={s.checking} disabled={!kit.repo}>
            {!s.checking && <RefreshCw />}{s.checking ? t("upd.checking") : t("upd.check")}
          </Button>
        } />
        <CardBody className="grid gap-4 sm:grid-cols-2">
          <div>
            <div className="text-[12px] text-muted">{t("upd.current")}</div>
            <div className="tabular text-[20px] font-bold" dir="ltr">v{kit.appVersion}</div>
          </div>
          <div>
            <div className="text-[12px] text-muted">{t("upd.latest")}</div>
            <div className="tabular text-[20px] font-bold" dir="ltr">{latest ? `v${latest.version}` : "—"}</div>
          </div>
          <div className="sm:col-span-2 text-[12.5px] text-muted">
            {s.lastChecked ? t("upd.lastChecked", { t: fmtDate(s.lastChecked, lang, { dateStyle: "medium", timeStyle: "short" } as Intl.DateTimeFormatOptions) }) : t("upd.never")}
          </div>
          <div className="sm:col-span-2 flex items-center gap-2 text-[13.5px]">
            {newer ? <><ArrowDownCircle className="size-4 text-accent" />{t("upd.available", { v: latest.version })}</> : latest ? <><CheckCircle2 className="size-4 text-success" />{t("upd.upToDate")}</> : null}
          </div>
          <div className="sm:col-span-2">
            <Switch checked={autoUpdate} onChange={(v) => set("autoUpdate", v)} label={t("upd.auto")} />
          </div>
        </CardBody>
      </Card>

      {s.error && (
        <div role="alert" className="flex items-start gap-3 rounded-lg border border-danger/25 bg-danger-soft px-4 py-3 text-[13px] text-danger">
          <TriangleAlert className="mt-0.5 size-4 shrink-0" />
          <div className="min-w-0 flex-1">
            <div>{t(`upd.err.${s.error.code}`)}</div>
            <div className="mt-1 break-words text-[11.5px] opacity-80" dir="ltr">{s.error.detail}</div>
          </div>
          <Button size="sm" variant="secondary" onClick={() => s.check(true)}>{t("upd.retry")}</Button>
        </div>
      )}

      {newer && latest && (
        <Card>
          <CardHeader title={`v${latest.version}`} description={latest.name} actions={
            !s.download?.file && isTauri ? (
              <Button variant="primary" onClick={() => s.downloadLatest()} disabled={!latest.installer || !!s.download}>
                <Download />{t("upd.download")}
              </Button>
            ) : null
          } />
          <CardBody className="flex flex-col gap-4">
            {s.download && s.download.phase !== "ready" && (
              <div className="flex flex-col gap-2">
                <div className="h-1.5 overflow-hidden rounded-full bg-surface-2">
                  <div className="h-full rounded-full bg-accent transition-[width] duration-200" style={{ width: `${pct}%` }} />
                </div>
                <div className="text-[12.5px] text-muted">{s.download.phase === "verifying" ? t("upd.verifying") : t("upd.downloading", { p: pct })}</div>
              </div>
            )}
            {s.download?.phase === "ready" && (
              <Button variant="primary" loading={s.installing} onClick={() => s.install()}>
                {t("upd.install")}
              </Button>
            )}
            {latest.notes && (
              <div>
                <div className="mb-2 text-[12px] font-semibold text-muted">{t("upd.notes")}</div>
                <div className="whitespace-pre-line text-[13px] leading-relaxed" dir="auto">{latest.notes}</div>
              </div>
            )}
          </CardBody>
        </Card>
      )}
    </div>
  );
}

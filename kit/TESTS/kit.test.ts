// Unit tests for the kit's pure logic. Run with `npm test` in any app that vendors the kit (kit/TESTS).
import { describe, expect, it, beforeEach } from "vitest";
import { cmpVersion, notesOf } from "@blueprint/updater/version";
import { classify } from "@blueprint/updater/updater";
import { arrangeGroups, type NavGroup } from "@blueprint/nav/nav-model";
import { translate } from "@blueprint/shared/i18n";
import { normalize } from "@blueprint/shared/utils";
import { accentCss, getAccentPresets, DEFAULT_ACCENTS } from "@blueprint/themes/theme";
import { usePrefs, defaultNav } from "@blueprint/settings/prefs";
import { kit, configureKit } from "@blueprint/shared/config";

configureKit({ storagePrefix: "test." });

describe("versions", () => {
  it("compares dotted versions numerically", () => {
    expect(cmpVersion("1.10.0", "1.9.9")).toBe(1);
    expect(cmpVersion("1.2.0", "1.2.1")).toBe(-1);
    expect(cmpVersion("v1.2", "1.2.0")).toBe(0);
  });
  it("keeps release notes above the install marker only", () => {
    expect(notesOf("new things\n<!-- install -->\n| table |")).toBe("new things");
    expect(notesOf("no marker")).toBe("no marker");
    expect(notesOf("")).toBe("");
  });
});

describe("updater errors", () => {
  it("classifies common failure messages", () => {
    expect(classify(new Error("rate limit exceeded")).code).toBe("rate");
    expect(classify(new Error("request timed out")).code).toBe("timeout");
    expect(classify(new Error("dns lookup failed")).code).toBe("dns");
    expect(classify(new Error("SHA-256 mismatch")).code).toBe("damaged");
    expect(classify(new Error("something odd")).code).toBe("unknown");
  });
});

describe("navigation arrangement", () => {
  const groups: NavGroup[] = [
    { id: "a", items: [
      { id: "home", label: "Home", icon: null, pinned: true },
      { id: "x", label: "X", icon: null },
      { id: "y", label: "Y", icon: null },
    ] },
  ];
  it("keeps the app order when nothing is set", () => {
    expect(arrangeGroups(groups, defaultNav()).flatMap((g) => g.items.map((i) => i.id))).toEqual(["home", "x", "y"]);
  });
  it("applies the user order, puts unlisted items after it", () => {
    const out = arrangeGroups(groups, { order: ["y", "home"], hidden: [] });
    expect(out[0].items.map((i) => i.id)).toEqual(["y", "home", "x"]);
  });
  it("hides items but never pinned ones", () => {
    const out = arrangeGroups(groups, { order: [], hidden: ["x", "home"] });
    expect(out[0].items.map((i) => i.id)).toEqual(["home", "y"]);
  });
});

describe("translations", () => {
  it("falls back to the key for a missing string", () => {
    expect(translate("ar", "no.such.key")).toBe("no.such.key");
  });
  it("replaces variables", () => {
    expect(translate("en", "job.left", { t: "5 min" })).toBe("5 min left");
  });
});

describe("search normalisation", () => {
  it("matches Arabic letter variants, diacritics and Arabic digits", () => {
    expect(normalize("أحمد")).toBe(normalize("احمد"));
    expect(normalize("مدرسة")).toBe(normalize("مدرسه"));
    expect(normalize("اللَّغة")).toBe(normalize("اللغة"));
    expect(normalize("٢٠٢٦")).toBe(normalize("2026"));
  });
});

describe("accents and preferences", () => {
  beforeEach(() => localStorage.clear());

  it("writes one CSS block per accent preset", () => {
    const css = accentCss();
    for (const a of DEFAULT_ACCENTS) expect(css).toContain(a.id);
    expect(getAccentPresets().length).toBe(DEFAULT_ACCENTS.length);
  });

  it("saves each change under the app's storage prefix", () => {
    usePrefs.getState().set("zoom", 120);
    expect(localStorage.getItem(kit.storagePrefix + "zoom")).toBe("120");
    usePrefs.getState().setNav({ hidden: ["x"] });
    expect(JSON.parse(localStorage.getItem(kit.storagePrefix + "nav") ?? "{}").hidden).toEqual(["x"]);
  });
});

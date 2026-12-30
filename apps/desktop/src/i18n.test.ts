import { describe, expect, it } from "vitest";
import i18n from "./i18n";
import { ABOUT_PAGES } from "./api";
import { NOTICE_ACTIONS } from "./components/NotificationCenter";

describe("i18n", () => {
  it("has every notice and action key in both languages", () => {
    for (const lng of ["en", "es"]) {
      const t = i18n.getFixedT(lng);
      for (const [kind, actions] of Object.entries(NOTICE_ACTIONS)) {
        expect(i18n.exists(`notif.${kind}`, { lng })).toBe(true);
        for (const a of actions) expect(i18n.exists(`actions.${a}`, { lng }), `${lng} actions.${a}`).toBe(true);
      }
      expect(t("notif.waiting")).not.toBe("notif.waiting");
    }
  });

  it("has the Safari onboarding in both languages with the same keys", () => {
    const keys = (lng: string) => Object.keys(i18n.getResourceBundle(lng, "translation").safari).sort();
    expect(keys("es")).toEqual(keys("en"));
    expect(keys("en")).toContain("open");
  });

  it("names every About button in both languages", () => {
    for (const lng of ["en", "es"]) {
      for (const p of ABOUT_PAGES) expect(i18n.exists(`about.${p}`, { lng }), `${lng} about.${p}`).toBe(true);
    }
  });

  it("has the torrent dialog in both languages with the same keys", () => {
    const keys = (lng: string) => Object.keys(i18n.getResourceBundle(lng, "translation").torrent).sort();
    expect(keys("es")).toEqual(keys("en"));
    for (const lng of ["en", "es"]) expect(i18n.exists("nav.torrents", { lng })).toBe(true);
  });
});

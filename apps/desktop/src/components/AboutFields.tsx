import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { ABOUT_PAGES, api } from "../api";

/** Version, license, library notices, source code and privacy policy. */
export function AboutFields() {
  const { t, i18n } = useTranslation();
  const [version, setVersion] = useState("");
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);
  return (
    <fieldset className="notify-prefs">
      <legend>{t("about.title")}</legend>
      <span>{t("about.version", { version })}</span>
      <span className="muted small">{t("about.license")}</span>
      <div className="about-links">
        {ABOUT_PAGES.map((page) => (
          <button
            key={page}
            type="button"
            className="btn small"
            onClick={() => {
              setError(null);
              api.openAbout(page, i18n.language).catch((e) => setError(String(e)));
            }}
          >
            {t(`about.${page}`)}
          </button>
        ))}
      </div>
      {error && <p className="error-text">{error}</p>}
    </fieldset>
  );
}

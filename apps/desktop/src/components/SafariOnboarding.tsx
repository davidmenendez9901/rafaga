import { useTranslation } from "react-i18next";
import { api } from "../api";
import { Modal } from "./Modal";

/** How to turn on the Safari extension. Shown once by itself, and from Settings. */
export function SafariOnboarding(props: { onClose: () => void }) {
  const { t } = useTranslation();
  const later = () => {
    void api.setSafariOnboarded();
    props.onClose();
  };
  return (
    <Modal title={t("safari.title")} onClose={later}>
      <p>{t("safari.intro")}</p>
      <ol className="steps">
        <li>{t("safari.step1")}</li>
        <li>{t("safari.step2")}</li>
        <li>{t("safari.step3")}</li>
      </ol>
      <p className="muted">{t("safari.limits")}</p>
      <div className="modal-actions">
        <button type="button" className="btn" onClick={later}>
          {t("safari.later")}
        </button>
        <button
          type="button"
          className="btn primary"
          onClick={() => {
            void api.openSafariSettings();
            props.onClose();
          }}
        >
          {t("safari.open")}
        </button>
      </div>
    </Modal>
  );
}

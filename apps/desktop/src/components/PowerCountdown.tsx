import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { PowerCountdown as Countdown } from "../api";
import { Modal } from "./Modal";

/** "The Mac will shut down in N s" with a Cancel button. */
export function PowerCountdown(props: { countdown: Countdown; onCancel: () => void; onDone: () => void }) {
  const { t } = useTranslation();
  const [left, setLeft] = useState(props.countdown.seconds);
  const onDone = useRef(props.onDone);
  onDone.current = props.onDone;
  const { seconds } = props.countdown;
  useEffect(() => {
    const started = Date.now();
    setLeft(seconds);
    const timer = window.setInterval(() => {
      const rest = seconds - Math.floor((Date.now() - started) / 1000);
      setLeft(Math.max(0, rest));
      if (rest <= 0) {
        window.clearInterval(timer);
        onDone.current();
      }
    }, 250);
    return () => window.clearInterval(timer);
  }, [props.countdown, seconds]);
  const key = props.countdown.action === "sleep" ? "power.sleepIn" : "power.shutdownIn";
  return (
    <Modal title={t("power.queueDone")} onClose={props.onCancel}>
      <p role="timer" aria-live="polite">
        {t(key, { seconds: left })}
      </p>
      <div className="actions">
        <button className="btn primary" autoFocus onClick={props.onCancel}>
          {t("power.cancel")}
        </button>
      </div>
    </Modal>
  );
}

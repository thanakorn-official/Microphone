/** The card beside the tray: whether the microphone is on, and the switch. */
import { Card, Keys } from "@noah/ui";
import { useCallback, useEffect, useState } from "react";
import { api, onChanged, type Overview } from "./api";
import { MOAI, stateOf } from "./App";
import { caps } from "./hotkey";
import { translator } from "./i18n";

export function TrayCard() {
  const [overview, setOverview] = useState<Overview | null>(null);
  const load = useCallback(() => { void api.overview().then(setOverview); }, []);
  useEffect(() => {
    load();
    const stop = onChanged(load);
    window.addEventListener("focus", load);
    return () => { window.removeEventListener("focus", load); void stop.then((off) => off()); };
  }, [load]);
  if (!overview) return null;
  const { mic, settings } = overview;
  document.documentElement.lang = settings.language;
  const t = translator(settings.language);
  const state = stateOf(mic);
  return (
    <div data-state={state}>
      <Card of={state === "none" ? "none" : MOAI[state]} title={t(state)} text={mic.current?.name ?? t("noneHint")} onFit={api.fitCard} onClose={api.closeCard}>
        {state !== "none" && <>
          {/* The same key as in the window: green while the microphone is live. */}
          <button type="button" className="switch" autoFocus onClick={() => void api.toggle()}>{t(state === "off" ? "unmute" : "mute")}</button>
          <p className="row">{t("hotkey")}<Keys keys={caps(settings.hotkey)} /></p>
        </>}
      </Card>
    </div>
  );
}

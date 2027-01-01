/** One window: the moai on the big key that shows and switches the microphone, and the hotkey that does it from anywhere. */
import { Ask, Box, Button, Frame, Hint, IconButton, Keys, Moai, Problem as Wrong, Select, Settings, Switch, type SelfUpdate } from "@noah/ui";
import { Settings2 } from "@noah/ui/signs";
import { microphone } from "@noah/ui/statues/microphone";
import { microphoneCut } from "@noah/ui/statues/microphoneCut";
import { microphoneNone } from "@noah/ui/statues/microphoneNone";
import { useCallback, useEffect, useState } from "react";
import { api, onChanged, onSelfUpdate, type Options, type Overview, type Problem } from "./api";
import { caps, press } from "./hotkey";
import { problemText, translator, type T } from "./i18n";
import licence from "../LICENSE?raw";

const parts = () => import("../THIRD_PARTY_NOTICES.txt?raw").then((file) => file.default);

function Hotkey({ overview, t, keep }: { overview: Overview; t: T; keep: (work: Promise<void>) => void }) {
  const [choosing, setChoosing] = useState(false);
  const [alone, setAlone] = useState(false);

  const stop = useCallback(() => { setChoosing(false); setAlone(false); void api.chooseHotkey(false); }, []);
  useEffect(() => {
    if (!choosing) return;
    const down = (event: KeyboardEvent) => {
      event.preventDefault();
      const pressed = press(event);
      setAlone(pressed.kind === "alone");
      if (pressed.kind === "cancel") stop();
      if (pressed.kind === "hotkey") { setChoosing(false); keep(api.setHotkey(pressed.hotkey)); }
    };
    // Leaving the window ends it, so the old hotkey is never left off by accident.
    window.addEventListener("keydown", down, true);
    window.addEventListener("blur", stop);
    return () => { window.removeEventListener("keydown", down, true); window.removeEventListener("blur", stop); };
  }, [choosing, keep, stop]);

  return (
    <>
      <Box plain>
        <div className="hotkey">
          {choosing ? <p className="press" role="status">{t(alone ? "alone" : "press")}</p> : <p>{t("hotkey")}<Keys keys={caps(overview.settings.hotkey)} /></p>}
          <Button onClick={() => { if (choosing) stop(); else { setChoosing(true); void api.chooseHotkey(true); } }}>{t(choosing ? "cancel" : "change")}</Button>
        </div>
      </Box>
      {!choosing && !overview.hotkeyWorks && !overview.old && <Wrong>{t("taken")}</Wrong>}
    </>
  );
}

function OldVersion({ t, keep }: { t: T; keep: (work: Promise<void>) => void }) {
  const [working, setWorking] = useState(false);
  return (
    <Ask title={t("oldTitle")} text={t("oldText")}>
      <Button disabled={working} onClick={() => { setWorking(true); keep(api.removeOld().finally(() => setWorking(false))); }}>{t(working ? "oldWorking" : "oldRemove")}</Button>
    </Ask>
  );
}

export const MOAI = { on: microphone, off: microphoneCut, none: microphoneNone } as const;
export const stateOf = (mic: Overview["mic"]) => !mic.current ? "none" : mic.muted ? "off" : "on";

export function App() {
  const [overview, setOverview] = useState<Overview | null>(null);
  const [self, setSelf] = useState<SelfUpdate>({ step: "idle" });
  const [problem, setProblem] = useState<Problem | null>(null);
  const [setting, setSetting] = useState(false);
  const load = useCallback(() => { void api.overview().then(setOverview); }, []);
  const keep = useCallback((work: Promise<void>) => {
    void work.then(() => setProblem(null), (error: Problem) => setProblem(error)).finally(load);
  }, [load]);

  useEffect(() => {
    load();
    void api.selfUpdate().then(setSelf);
    const stops = [onChanged(load), onSelfUpdate(setSelf)];
    window.addEventListener("focus", load);
    return () => { window.removeEventListener("focus", load); for (const stop of stops) void stop.then((off) => off()); };
  }, [load]);
  useEffect(() => { if (overview) document.documentElement.lang = overview.settings.language; }, [overview]);

  if (!overview) return null;
  const { mic, settings } = overview;
  const { language } = settings;
  const t = translator(language);
  const state = stateOf(mic);
  const change = (part: Partial<Options>) => keep(api.saveOptions({ ...settings, ...part }));

  const says = t(state === "none" ? "noneCap" : state === "off" ? "unmute" : "mute");

  return (
    <Frame of={microphone} name="Microphone" at={setting ? "settings" : "key"} top={<>
      {(self.step === "available" || self.step === "ready") && <Button kind="primary" onClick={() => void api.installUpdate()}>{t("update", { version: self.version })}</Button>}
      <IconButton icon={Settings2} name={t("settings")} aria-pressed={setting} onClick={() => setSetting(!setting)} />
    </>}>
      {setting ? (
        <Settings of={microphone} name="Microphone" version={overview.version} language={language} onLanguage={(language) => change({ language })}
          start={{ on: overview.startWithWindows, onChange: (on) => keep(api.setStartWithWindows(on)) }}
          work={<>
            <Switch label={t("notice")} on={settings.notice} onChange={(notice) => change({ notice })} />
            <Switch label={t("keepRunning")} hint={t("keepHint")} on={settings.keepRunning} onChange={(keepRunning) => change({ keepRunning })} />
          </>}
          update={self} auto={settings.autoUpdate} onAuto={(autoUpdate) => change({ autoUpdate })} onCheck={() => void api.checkUpdate()} onInstall={() => void api.installUpdate()}
          licence={licence} parts={parts} onClose={() => setSetting(false)} />
      ) : (
        <div className="mic" data-state={state}>
          <div className="stage">
            <button type="button" className="key" disabled={state === "none"} aria-pressed={state === "off"} aria-label={says} onClick={() => void api.toggle()}>
              <Moai of={MOAI[state]} unit="clamp(64px, 15dvh, 96px)" />
              <span className="cap">{says}</span>
            </button>
          </div>
          <div className="about-it">
            <h1 role="status">{t(state)}</h1>
            {problem && <Wrong close={{ name: t("dismiss"), run: () => setProblem(null) }}>{problemText(language, problem)}</Wrong>}
            {mic.current ? <Select label={t("mic")} value={mic.current.id} options={mic.devices.map((device) => [device.id, device.name] as const)} onPick={(id) => keep(api.chooseMic(id))} />
              : <><Hint>{t("noneHint")}</Hint><Button onClick={() => void api.soundSettings()}>{t("soundSettings")}</Button></>}
            {overview.old && <OldVersion t={t} keep={keep} />}
            <Hotkey overview={overview} t={t} keep={keep} />
          </div>
        </div>
      )}
    </Frame>
  );
}

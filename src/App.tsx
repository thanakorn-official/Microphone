/** One window: the moai on the big key that shows and switches the microphone, and everything there is to set below it. */
import { About, Ask, Button, Choice, Hint, Keys, Moai, Panel, Problem as Wrong, Switch } from "@noah/ui";
import { ChevronDown } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, onChanged, onSelfUpdate, type Options, type Overview, type Problem, type SelfUpdate } from "./api";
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
    <section className="hotkey" aria-label={t("hotkey")}>
      <div className="row">
        {choosing ? <p className="press" role="status">{t(alone ? "alone" : "press")}</p> : (
          <p className="caps">{t("hotkey")}<Keys keys={caps(overview.settings.hotkey)} /></p>
        )}
        <Button onClick={() => { if (choosing) stop(); else { setChoosing(true); void api.chooseHotkey(true); } }}>{t(choosing ? "cancel" : "change")}</Button>
      </div>
      {!choosing && !overview.hotkeyWorks && !overview.old && <Wrong>{t("taken")}</Wrong>}
    </section>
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

function selfText(self: SelfUpdate, t: T): string {
  if (self.step === "failed") return t(`self.${self.reason}`);
  if (self.step === "downloading") return t("self.downloading", { percent: self.percent });
  if (self.step === "available" || self.step === "ready") return "";
  return t(`self.${self.step}`);
}

export const MOAI = { on: "live", off: "muted", none: "microphone" } as const;
export const stateOf = (mic: Overview["mic"]) => !mic.current ? "none" : mic.muted ? "off" : "on";

export function App() {
  const [overview, setOverview] = useState<Overview | null>(null);
  const [self, setSelf] = useState<SelfUpdate>({ step: "idle" });
  const [problem, setProblem] = useState<Problem | null>(null);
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

  return (
    <main data-state={state}>
      <button type="button" className="key" disabled={state === "none"} aria-pressed={state === "off"} aria-label={t(state === "none" ? "noneCap" : state === "off" ? "unmute" : "mute")} onClick={() => void api.toggle()}>
        <Moai of={MOAI[state]} size={172} state={state === "none" ? "ghost" : "whole"} />
        <span className="cap">{t(state === "none" ? "noneCap" : state === "off" ? "unmute" : "mute")}</span>
      </button>
      <h1 role="status">{t(state)}</h1>
      {mic.current ? (
        <label className="mic">
          <span className="hidden">{t("mic")}</span>
          <select value={mic.current.id} onChange={(event) => keep(api.chooseMic(event.target.value))}>
            {mic.devices.map((device) => <option key={device.id} value={device.id}>{device.name}</option>)}
          </select>
          <ChevronDown size={16} aria-hidden="true" />
        </label>
      ) : <div className="missing"><Hint>{t("noneHint")}</Hint><Button onClick={() => void api.soundSettings()}>{t("soundSettings")}</Button></div>}

      <Panel edge="bottom">
        {problem && <Wrong close={{ name: t("dismiss"), run: () => setProblem(null) }}>{problemText(language, problem)}</Wrong>}
        {overview.old && <OldVersion t={t} keep={keep} />}
        <Hotkey overview={overview} t={t} keep={keep} />
        <Switch label={t("notice")} on={settings.notice} onChange={(notice) => change({ notice })} />
        <Switch label={t("keepRunning")} on={settings.keepRunning} onChange={(keepRunning) => change({ keepRunning })} />
        <Switch label={t("startWithWindows")} on={overview.startWithWindows} onChange={(on) => keep(api.setStartWithWindows(on))} />
        <Switch label={t("autoUpdate")} on={settings.autoUpdate} onChange={(autoUpdate) => change({ autoUpdate })} />
        <Choice label={t("language")} value={language} options={[["th", "ไทย"], ["en", "English"]]} onPick={(language) => change({ language })} />
        <footer className="row">
          <span className="version" role="status">{t("version", { version: overview.version })} {selfText(self, t)}</span>
          {self.step === "available" || self.step === "ready"
            ? <Button kind="primary" onClick={() => void api.installUpdate()}>{t("update", { version: self.version })}</Button>
            : <Button disabled={self.step === "checking" || self.step === "downloading"} onClick={() => void api.checkUpdate()}>{t("check")}</Button>}
        </footer>
        <About of="microphone" name="Microphone" language={language} licence={licence} parts={parts} />
      </Panel>
    </main>
  );
}

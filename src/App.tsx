/** One window: the big key that shows and switches the microphone, and everything there is to set below it. */
import { ChevronDown, Mic, MicOff } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, onChanged, onSelfUpdate, type Options, type Overview, type Problem, type SelfUpdate } from "./api";
import { caps, press } from "./hotkey";
import { problemText, translator, type T } from "./i18n";
import { Switch } from "./Switch";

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
          <p className="caps"><span className="label">{t("hotkey")}</span>{caps(overview.settings.hotkey).map((cap) => <kbd key={cap}>{cap}</kbd>)}</p>
        )}
        <button type="button" onClick={() => { if (choosing) stop(); else { setChoosing(true); void api.chooseHotkey(true); } }}>{t(choosing ? "cancel" : "change")}</button>
      </div>
      {!choosing && !overview.hotkeyWorks && !overview.old && <p className="problem">{t("taken")}</p>}
    </section>
  );
}

function OldVersion({ t, keep }: { t: T; keep: (work: Promise<void>) => void }) {
  const [working, setWorking] = useState(false);
  return (
    <section className="old">
      <h2>{t("oldTitle")}</h2>
      <p>{t("oldText")}</p>
      <button type="button" disabled={working} onClick={() => { setWorking(true); keep(api.removeOld().finally(() => setWorking(false))); }}>{t(working ? "oldWorking" : "oldRemove")}</button>
    </section>
  );
}

function selfText(self: SelfUpdate, t: T): string {
  if (self.step === "failed") return t(`self.${self.reason}`);
  if (self.step === "downloading") return t("self.downloading", { percent: self.percent });
  if (self.step === "available" || self.step === "ready") return "";
  return t(`self.${self.step}`);
}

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
  const state = !mic.current ? "none" : mic.muted ? "off" : "on";
  const change = (part: Partial<Options>) => keep(api.saveOptions({ ...settings, ...part }));

  return (
    <main data-state={state}>
      <button type="button" className="key" disabled={state === "none"} aria-pressed={state === "off"} aria-label={t(state === "off" ? "unmute" : "mute")} onClick={() => void api.toggle()}>
        <span className="cap">{state === "on" ? <Mic size={64} strokeWidth={1.6} /> : <MicOff size={64} strokeWidth={1.6} />}</span>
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
      ) : <p className="hint">{t("noneHint")}</p>}

      <div className="sheet">
        {problem && <p className="problem" role="alert">{problemText(language, problem)}</p>}
        {overview.old && <OldVersion t={t} keep={keep} />}
        <Hotkey overview={overview} t={t} keep={keep} />
        <Switch label={t("notice")} on={settings.notice} onChange={(notice) => change({ notice })} />
        <Switch label={t("keepRunning")} on={settings.keepRunning} onChange={(keepRunning) => change({ keepRunning })} />
        <Switch label={t("startWithWindows")} on={overview.startWithWindows} onChange={(on) => keep(api.setStartWithWindows(on))} />
        <Switch label={t("autoUpdate")} on={settings.autoUpdate} onChange={(autoUpdate) => change({ autoUpdate })} />
        <footer className="row">
          <span className="hint" role="status">{t("version", { version: overview.version })} {selfText(self, t)}</span>
          {self.step === "available" || self.step === "ready"
            ? <button type="button" className="primary" onClick={() => void api.installUpdate()}>{t("update", { version: self.version })}</button>
            : <button type="button" disabled={self.step === "checking" || self.step === "downloading"} onClick={() => void api.checkUpdate()}>{t("check")}</button>}
          <button type="button" aria-label={t("language")} onClick={() => change({ language: language === "th" ? "en" : "th" })}>{language === "th" ? "EN" : "ไทย"}</button>
        </footer>
      </div>
    </main>
  );
}

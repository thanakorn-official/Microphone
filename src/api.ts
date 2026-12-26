import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface Device { id: string; name: string }
export interface Options { notice: boolean; keepRunning: boolean; autoUpdate: boolean; language: "th" | "en" }
export interface Overview {
  mic: { devices: Device[]; current: Device | null; muted: boolean };
  settings: Options & { hotkey: string };
  hotkeyWorks: boolean;
  startWithWindows: boolean;
  old: boolean;
  version: string;
}
export type Problem = "hotkey" | "disk" | "oldStays";
export type SelfUpdate =
  | { step: "idle" | "checking" | "upToDate" }
  | { step: "available" | "ready"; version: string; notes: string }
  | { step: "downloading"; version: string; percent: number }
  | { step: "failed"; reason: "offline" | "signature" | "install" };

export const api = {
  overview: () => invoke<Overview>("overview"),
  toggle: () => invoke<void>("toggle"),
  soundSettings: () => invoke<void>("sound_settings"),
  chooseMic: (id: string) => invoke<void>("choose_mic", { id }),
  chooseHotkey: (choosing: boolean) => invoke<void>("choose_hotkey", { choosing }),
  setHotkey: (hotkey: string) => invoke<void>("set_hotkey", { hotkey }),
  saveOptions: ({ notice, keepRunning, autoUpdate, language }: Options) =>
    invoke<void>("save_options", { notice, keepRunning, autoUpdate, language }),
  setStartWithWindows: (on: boolean) => invoke<void>("set_start_with_windows", { on }),
  removeOld: () => invoke<void>("remove_old"),
  selfUpdate: () => invoke<SelfUpdate>("self_update_state"),
  checkUpdate: () => invoke<void>("self_update_check"),
  installUpdate: () => invoke<void>("self_update_install"),
  fitCard: (height: number, first: boolean) => invoke<void>("card_fit", { height, first }),
  closeCard: () => invoke<void>("card_close"),
};
export const onChanged = (run: () => void) => listen("microphone://changed", run);
export const onSelfUpdate = (run: (state: SelfUpdate) => void) =>
  listen<SelfUpdate>("noah://self-update", (event) => run(event.payload));

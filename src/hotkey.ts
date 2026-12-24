/** Hotkeys by the place of the key, so they work the same on a Thai and an English layout. */
const MODIFIERS = /^(Control|Alt|Shift|Meta)(Left|Right)$/;
/** Keys that would stop working for typing if they were taken alone. */
const TYPING = /^(Key|Digit|Space$|Enter$|Backspace$|Tab$|Minus$|Equal$|Comma$|Period$|Slash$|Backslash$|Semicolon$|Quote$|Backquote$|Bracket|Arrow)/;

export type Press = { kind: "cancel" } | { kind: "wait" } | { kind: "alone" } | { kind: "hotkey"; hotkey: string };

type Keys = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

/** What a key press means while a hotkey is being chosen. */
export function press(event: Keys): Press {
  const { code } = event;
  if (code === "Escape") return { kind: "cancel" };
  if (code === "" || MODIFIERS.test(code)) return { kind: "wait" };
  const strong = event.ctrlKey || event.altKey || event.metaKey;
  // Shift alone still types capitals.
  if (!strong && TYPING.test(code)) return { kind: "alone" };
  const parts = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Super", code];
  return { kind: "hotkey", hotkey: parts.filter(Boolean).join("+") };
}

const NAMES: Record<string, string> = {
  Super: "Win", Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\",
  Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→",
};

/** The keycaps of a hotkey: `Alt+Shift+KeyV` is Alt, Shift, V. */
export function caps(hotkey: string): string[] {
  return hotkey.split("+").map((part) => NAMES[part] ?? part.replace(/^(Key|Digit)(?=.$)/, "").replace(/^Numpad/, "Num "));
}

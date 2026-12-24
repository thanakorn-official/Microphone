import { expect, test } from "vitest";
import { caps, press } from "./hotkey";

const key = (code: string, held: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) =>
  press({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...held });

test("a key with a modifier is a hotkey, in a fixed order", () => {
  expect(key("KeyV", { shiftKey: true, altKey: true })).toEqual({ kind: "hotkey", hotkey: "Alt+Shift+KeyV" });
  expect(key("F8")).toEqual({ kind: "hotkey", hotkey: "F8" });
});

test("a key needed for typing is not taken alone", () => {
  expect(key("KeyV").kind).toBe("alone");
  expect(key("KeyV", { shiftKey: true }).kind).toBe("alone");
  expect(key("ShiftLeft", { shiftKey: true }).kind).toBe("wait");
  expect(key("Escape").kind).toBe("cancel");
});

test("keycaps read like the keyboard", () => {
  expect(caps("Alt+Shift+KeyV")).toEqual(["Alt", "Shift", "V"]);
  expect(caps("Super+Digit1")).toEqual(["Win", "1"]);
  expect(caps("Ctrl+NumpadAdd")).toEqual(["Ctrl", "Num Add"]);
});

import type { Problem } from "./api";

const th = {
  on: "ไมค์เปิดอยู่", off: "ปิดไมค์แล้ว", none: "ไม่พบไมโครโฟน",
  noneHint: "เสียบไมค์แล้วโปรแกรมจะเจอเอง", noneCap: "ไม่มีไมค์", soundSettings: "เปิดตั้งค่าเสียงของ Windows",
  mute: "ปิดไมค์", unmute: "เปิดไมค์",
  mic: "ไมโครโฟน",
  hotkey: "ปุ่มลัด", change: "เปลี่ยน", cancel: "ยกเลิก", dismiss: "ปิดคำเตือนนี้",
  press: "กดปุ่มที่ต้องการ (Esc เพื่อยกเลิก)",
  alone: "ปุ่มนี้ใช้พิมพ์ กดคู่กับ Ctrl, Alt หรือ Win",
  taken: "โปรแกรมอื่นใช้ปุ่มลัดนี้อยู่ เลือกปุ่มอื่น หรือปิดโปรแกรมนั้น",
  notice: "แจ้งบนจอเมื่อเปิดหรือปิดไมค์",
  settings: "ตั้งค่า", keepRunning: "ปิดหน้าต่างแล้วปุ่มลัดยังใช้ได้", keepHint: "Microphone อยู่ในแถบไอคอนข้างนาฬิกา",
  oldTitle: "Mic Mute Controller รุ่นเดิมยังอยู่ในเครื่อง",
  oldText: "ย้ายค่าที่ตั้งไว้มาให้แล้ว ถอนรุ่นเดิมออก เพื่อไม่ให้สองโปรแกรมแย่งปุ่มลัดกัน",
  oldRemove: "ปิดและถอนรุ่นเดิม", oldWorking: "กำลังถอน",
  update: "อัปเดตเป็น {version}",
} as const;
export type Key = keyof typeof th;
const en: Record<Key, string> = {
  on: "Microphone on", off: "Muted", none: "No microphone found",
  noneHint: "Plug one in and it shows up here.", noneCap: "No microphone", soundSettings: "Open sound settings",
  mute: "Mute", unmute: "Unmute",
  mic: "Microphone",
  hotkey: "Hotkey", change: "Change", cancel: "Cancel", dismiss: "Close this warning",
  press: "Press the keys you want (Esc to cancel)",
  alone: "That key is for typing. Hold Ctrl, Alt or Win with it.",
  taken: "Another program uses this hotkey. Choose another, or close that program.",
  notice: "Show a notice when it switches",
  settings: "Settings", keepRunning: "Keep the hotkey working when the window closes", keepHint: "Microphone stays next to the clock.",
  oldTitle: "The old Mic Mute Controller is still installed",
  oldText: "Your settings have moved here. Uninstall the old one so the two do not fight over the hotkey.",
  oldRemove: "Close and uninstall it", oldWorking: "Uninstalling",
  update: "Update to {version}",
};
const problems: Record<"th" | "en", Record<Problem, string>> = {
  th: { hotkey: "ใช้ปุ่มนี้ไม่ได้ เลือกปุ่มอื่น", disk: "บันทึกไม่ได้ เช็กพื้นที่ว่างในเครื่อง", oldStays: "ถอนไม่สำเร็จ ลองถอนจาก การตั้งค่า > แอป ของ Windows" },
  en: { hotkey: "This key cannot be used. Choose another.", disk: "Could not save. Check your free disk space.", oldStays: "Could not uninstall it. Try Settings > Apps in Windows." },
};
export type T = (key: Key, values?: Record<string, string | number>) => string;
export function translator(language: "th" | "en"): T {
  const texts: Record<Key, string> = language === "th" ? th : en;
  return (key, values = {}) => texts[key].replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}
export const problemText = (language: "th" | "en", problem: Problem) => problems[language][problem];

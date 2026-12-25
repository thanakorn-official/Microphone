# Microphone

เปิดปิดไมโครโฟนด้วยปุ่มลัดเดียวจากทุกหน้าจอบน Windows แม้กำลังเล่นเกมเต็มจอ เป็น Toolkit ของ [NOAH](https://github.com/thanakorn-official/NOAH) และใช้เดี่ยว ๆ ได้

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/window-dark.png">
  <img src="docs/window-light.png" alt="หน้าต่าง Microphone: ปุ่มใหญ่สีเขียวเมื่อไมค์เปิดอยู่ และค่าที่ตั้งได้ด้านล่าง" width="320">
</picture>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/card-dark.png">
  <img src="docs/card-light.png" alt="การ์ดข้างนาฬิกา: สถานะไมค์ ปุ่มปิดไมค์ และปุ่มลัด" width="340">
</picture>

- ปุ่มลัดเลือกเองได้
- คลิกไอคอนข้างนาฬิกาเพื่อดูสถานะและปิดไมค์จากการ์ด คลิกกลางเพื่อเปิดปิดทันที คลิกขวาเพื่อเปิดหน้าต่างหรือออก
- แจ้งบนจอทุกครั้งที่เปิดหรือปิด คลิกทะลุได้และไม่แย่งหน้าต่างที่ใช้อยู่
- ปิดหน้าต่างแล้วปุ่มลัดยังทำงานต่อ
- อัปเดตตัวเองได้ ทุกไฟล์ต้องผ่านการตรวจลายเซ็นก่อนติดตั้ง
- ภาษาไทยและอังกฤษ

## ติดตั้ง

ติดตั้งผ่าน NOAH หรือโหลด `Microphone_<เวอร์ชัน>_x64-setup.exe` จาก[หน้า Releases](https://github.com/thanakorn-official/Microphone/releases/latest) ไม่ต้องใช้สิทธิ์ผู้ดูแล

ถ้าเคยใช้ Mic Mute Controller รุ่น 1 โปรแกรมจะย้ายค่าที่ตั้งไว้มาให้ และมีปุ่มให้ถอนรุ่นเดิม ซอร์สโค้ดรุ่น 1 (Python) อยู่ที่ tag [`v1.1`](https://github.com/thanakorn-official/Microphone/tree/v1.1)

## พัฒนา

ต้องมี Node.js 24, Rust 1.92 ขึ้นไป (MSVC) และ WebView2

```powershell
corepack enable
pnpm install
pnpm tauri dev
```

ตรวจงาน: `pnpm typecheck`, `pnpm test` และ `cargo test` ใน `src-tauri` เทสต์จะอ่านไมค์จริงและเขียนค่าเดิมกลับ ไมค์จึงไม่เปลี่ยน

```text
src/                   หน้าต่าง (React)
src-tauri/src/audio.rs ไมโครโฟนและสวิตช์ปิดเสียงของ Windows
src-tauri/src/osd.rs   แจ้งเตือนบนจอ
src-tauri/src/old.rs   ย้ายค่าจากรุ่น 1 และถอนรุ่น 1
```

ปล่อยเวอร์ชันใหม่ตาม[วิธีของ NOAH](https://github.com/thanakorn-official/NOAH/blob/main/docs/RELEASING.md)

## ผู้สร้าง

© 2026 Thanakorn Ruenayu ([@thanakorn-official](https://github.com/thanakorn-official)) โค้ดใช้สัญญาอนุญาต [MIT](LICENSE) ซึ่งให้นำไปใช้ต่อได้ แต่ต้องคงชื่อผู้สร้างไว้

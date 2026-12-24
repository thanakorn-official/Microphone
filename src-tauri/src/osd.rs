//! The notice near the bottom of the screen. It is a plain Windows window, not a web view, so the
//! program stays small while it waits in the tray. Clicks go through it and it never takes the focus.

use std::sync::{Mutex, PoisonError, mpsc};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_END_ELLIPSIS,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetDC, GetMonitorInfoW, GetTextExtentPoint32W, HDC, HFONT, InvalidateRect,
    MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetForegroundWindow,
    GetMessageW, HWND_TOPMOST, KillTimer, LWA_ALPHA, MSG, PostMessageW, RegisterClassW, SW_HIDE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow,
    WM_APP, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

const SHOW: u32 = WM_APP + 1;
const HIDE_TIMER: usize = 1;
const SHOWN_MS: u32 = 1500;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
const BACK: COLORREF = rgb(0x25, 0x23, 0x27);
const TEXT: COLORREF = rgb(0xf0, 0xee, 0xf0);
const FAINT: COLORREF = rgb(0xb9, 0xb4, 0xbb);
const ON: COLORREF = rgb(0x6f, 0xcf, 0x97);
const OFF: COLORREF = rgb(0xff, 0x8a, 0x7a);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    On,
    Off,
    None,
}

struct Notice {
    kind: Kind,
    title: Vec<u16>,
    detail: Vec<u16>,
}

static NOTICE: Mutex<Option<Notice>> = Mutex::new(None);

/// The window's handle, only ever used to post messages to it, which any thread may do.
pub struct Osd(Option<isize>);

impl Osd {
    pub fn start() -> Self {
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            // SAFETY: the window lives and dies on this thread, which runs its message loop.
            unsafe {
                let window = create();
                let _ = tell.send(window.map(|window| window.0 as isize).ok());
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
            }
        });
        Self(told.recv().ok().flatten())
    }

    pub fn show(&self, kind: Kind, title: &str, detail: &str) {
        let Some(window) = self.0 else { return };
        *NOTICE.lock().unwrap_or_else(PoisonError::into_inner) = Some(Notice {
            kind,
            title: title.encode_utf16().collect(),
            detail: detail.encode_utf16().collect(),
        });
        // SAFETY: posting to a window of another thread is allowed; a gone window is an error.
        unsafe {
            let _ = PostMessageW(Some(HWND(window as *mut _)), SHOW, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe fn create() -> windows::core::Result<HWND> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            lpszClassName: w!("NoahMicrophoneNotice"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            class.lpszClassName,
            w!("Microphone"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        SetLayeredWindowAttributes(window, COLORREF(0), 240, LWA_ALPHA)?;
        // Windows 10 has no round corners and says so; square is fine there.
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
        Ok(window)
    }
}

unsafe fn font(face: PCWSTR, size: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            Default::default(),
            Default::default(),
            CLEARTYPE_QUALITY,
            0,
            face,
        )
    }
}

struct Fonts {
    title: HFONT,
    detail: HFONT,
    icon: HFONT,
}

impl Fonts {
    unsafe fn new(scale: impl Fn(i32) -> i32) -> Self {
        unsafe {
            Self {
                title: font(w!("Leelawadee UI"), scale(16), 700),
                detail: font(w!("Leelawadee UI"), scale(13), 400),
                // On Windows 10 and 11 alike.
                icon: font(w!("Segoe MDL2 Assets"), scale(24), 400),
            }
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: made by `new`, and no device context holds them any more.
        unsafe {
            for font in [self.title, self.detail, self.icon] {
                let _ = DeleteObject(font.into());
            }
        }
    }
}

unsafe fn width(dc: HDC, font: HFONT, text: &[u16]) -> i32 {
    unsafe {
        let old = SelectObject(dc, font.into());
        let mut size = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, text, &mut size);
        SelectObject(dc, old);
        size.cx
    }
}

/// Puts the window at the bottom centre of the screen the user is looking at, as wide as its text.
unsafe fn place(window: HWND, notice: &Notice) {
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return;
        }
        let (mut dpi, mut same) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        let scale = |pixels: i32| pixels * dpi as i32 / 96;
        SCALE.store(dpi, std::sync::atomic::Ordering::Relaxed);
        let fonts = Fonts::new(scale);
        let dc = GetDC(Some(window));
        let text =
            width(dc, fonts.title, &notice.title).max(width(dc, fonts.detail, &notice.detail));
        ReleaseDC(Some(window), dc);
        let wide = (scale(64) + text + scale(22)).min(scale(420));
        let high = scale(64);
        let work = info.rcWork;
        let left = work.left + (work.right - work.left - wide) / 2;
        let top = work.bottom - high - scale(48);
        let _ = SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            left,
            top,
            wide,
            high,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(window), None, true);
    }
}

static SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(96);

unsafe fn paint(window: HWND, notice: &Notice) {
    unsafe {
        let dpi = SCALE.load(std::sync::atomic::Ordering::Relaxed) as i32;
        let scale = |pixels: i32| pixels * dpi / 96;
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &mut paint);
        let mut area = RECT::default();
        let _ = GetClientRect(window, &mut area);
        let back = CreateSolidBrush(BACK);
        FillRect(dc, &area, back);
        let _ = DeleteObject(back.into());
        SetBkMode(dc, TRANSPARENT);
        let fonts = Fonts::new(scale);
        let (color, icon) = match notice.kind {
            Kind::On => (ON, 0xE720u16),
            Kind::Off => (OFF, 0xEC54),
            Kind::None => (FAINT, 0xEC54),
        };
        let draw = |font: HFONT, color, text: &[u16], mut place: RECT| {
            let old = SelectObject(dc, font.into());
            SetTextColor(dc, color);
            let mut text = text.to_vec();
            let how = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS;
            DrawTextW(dc, &mut text, &mut place, how);
            SelectObject(dc, old);
        };
        let row = |left, top, bottom| RECT {
            left,
            top,
            right: area.right - scale(18),
            bottom,
        };
        draw(fonts.icon, color, &[icon], row(scale(22), 0, area.bottom));
        if notice.detail.is_empty() {
            draw(
                fonts.title,
                TEXT,
                &notice.title,
                row(scale(62), 0, area.bottom),
            );
        } else {
            draw(
                fonts.title,
                TEXT,
                &notice.title,
                row(scale(62), scale(9), scale(35)),
            );
            draw(
                fonts.detail,
                FAINT,
                &notice.detail,
                row(scale(62), scale(33), scale(55)),
            );
        }
        let _ = EndPaint(window, &paint);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            SHOW | WM_PAINT => {
                let notice = NOTICE.lock().unwrap_or_else(PoisonError::into_inner);
                match &*notice {
                    Some(notice) if message == SHOW => {
                        place(window, notice);
                        SetTimer(Some(window), HIDE_TIMER, SHOWN_MS, None);
                    }
                    Some(notice) => paint(window, notice),
                    None => return DefWindowProcW(window, message, w, l),
                }
                LRESULT(0)
            }
            WM_TIMER => {
                let _ = KillTimer(Some(window), HIDE_TIMER);
                let _ = ShowWindow(window, SW_HIDE);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, w, l),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows the real notice for a look at it: `cargo test notice -- --ignored`.
    #[test]
    #[ignore = "draws on the screen"]
    fn the_notice_shows() {
        let osd = Osd::start();
        let on = std::env::var("NOTICE").as_deref() == Ok("on");
        let (kind, title) = if on {
            (Kind::On, "เปิดไมค์แล้ว")
        } else {
            (Kind::Off, "ปิดไมค์แล้ว")
        };
        osd.show(kind, title, "Microphone-Laptop (AMD Audio Device)");
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

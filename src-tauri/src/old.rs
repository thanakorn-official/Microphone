//! Version 1, "Mic Mute Controller": its settings are taken over, and the user can have it removed so
//! that two programs do not switch one microphone.

use crate::audio::Choice;
use crate::settings::{DEFAULT_HOTKEY, Language, Settings};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "MicMuteController";
const EXE: &str = "Mic_Control.exe";
const WAIT: Duration = Duration::from_secs(60);

pub struct Old {
    folder: PathBuf,
    uninstaller: PathBuf,
}

#[derive(Deserialize)]
struct OldSettings {
    hotkey: Option<String>,
    mic_name: Option<String>,
    show_osd: Option<bool>,
    close_to_tray: Option<bool>,
    language: Option<String>,
}

pub fn find() -> Option<Old> {
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| {
            let list = RegKey::predef(root)
                .open_subkey_with_flags(UNINSTALL, KEY_READ)
                .ok()?;
            list.enum_keys().flatten().find_map(|name| {
                let entry = list.open_subkey(name).ok()?;
                let text = |value: &str| entry.get_value::<String, _>(value).ok();
                text("DisplayName")?
                    .starts_with("Mic Mute Controller")
                    .then_some(())?;
                let folder = PathBuf::from(text("InstallLocation")?.trim_matches('"'));
                let uninstaller = PathBuf::from(text("UninstallString")?.trim_matches('"'));
                (folder.join(EXE).is_file() && uninstaller.is_file()).then_some(Old {
                    folder,
                    uninstaller,
                })
            })
        })
}

/// `alt+shift+v` as version 1 wrote it, in today's form.
fn hotkey(old: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut key = None;
    for part in old.split('+').map(|part| part.trim().to_lowercase()) {
        let modifier = match part.as_str() {
            "ctrl" | "control" => Some("Ctrl"),
            "alt" | "menu" => Some("Alt"),
            "shift" => Some("Shift"),
            "win" | "windows" => Some("Super"),
            _ => None,
        };
        match modifier {
            Some(modifier) => parts.push(modifier.to_string()),
            None => key = Some(code(&part)?),
        }
    }
    parts.push(key?);
    Some(parts.join("+"))
}

fn code(old: &str) -> Option<String> {
    let named = match old {
        "space" => "Space",
        "tab" => "Tab",
        "capslock" => "CapsLock",
        "pause" => "Pause",
        "insert" => "Insert",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "prior" => "PageUp",
        "next" => "PageDown",
        "num_lock" => "NumLock",
        "scroll_lock" => "ScrollLock",
        "multiply" => "NumpadMultiply",
        "add" => "NumpadAdd",
        "subtract" => "NumpadSubtract",
        "divide" => "NumpadDivide",
        "grave" => "Backquote",
        "minus" => "Minus",
        "equal" => "Equal",
        "backslash" => "Backslash",
        "bracketleft" => "BracketLeft",
        "bracketright" => "BracketRight",
        "semicolon" => "Semicolon",
        "apostrophe" => "Quote",
        "comma" => "Comma",
        "period" => "Period",
        "slash" => "Slash",
        _ => "",
    };
    let mut letters = old.chars();
    match (letters.next()?, letters.as_str()) {
        _ if !named.is_empty() => Some(named.into()),
        (letter, "") if letter.is_ascii_alphabetic() => {
            Some(format!("Key{}", letter.to_ascii_uppercase()))
        }
        (digit, "") if digit.is_ascii_digit() => Some(format!("Digit{digit}")),
        ('f', number) if (1..=12).contains(&number.parse::<u8>().ok()?) => {
            Some(format!("F{number}"))
        }
        _ => None,
    }
}

fn read(file: &Path) -> Option<Settings> {
    let old: OldSettings = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    let new = Settings::default();
    Some(Settings {
        hotkey: old
            .hotkey
            .as_deref()
            .and_then(hotkey)
            .unwrap_or(DEFAULT_HOTKEY.into()),
        mic: Choice {
            id: None,
            name: old.mic_name,
        },
        notice: old.show_osd.unwrap_or(new.notice),
        keep_running: old.close_to_tray.unwrap_or(new.keep_running),
        language: if old.language.as_deref() == Some("en") {
            Language::En
        } else {
            Language::Th
        },
        ..new
    })
}

impl Old {
    pub fn settings(&self) -> Option<Settings> {
        read(&self.folder.join("mic_config.json"))
    }

    pub fn starts_with_windows() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .and_then(|run| run.get_value::<String, _>(RUN_NAME))
            .is_ok()
    }

    /// Closes version 1, runs its own uninstaller and waits until it is gone.
    pub fn remove(self) -> bool {
        let exe = self.folder.join(EXE);
        let mut system = System::new();
        let what = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        for process in system.processes().values() {
            let same = |path: &Path| path.as_os_str().eq_ignore_ascii_case(exe.as_os_str());
            if process.exe().is_some_and(same) {
                process.kill();
                process.wait();
            }
        }
        let quiet = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"];
        if Command::new(&self.uninstaller)
            .args(quiet)
            .status()
            .is_err()
        {
            return false;
        }
        let start = Instant::now();
        while find().is_some() {
            if start.elapsed() > WAIT {
                return false;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if let Ok(run) =
            RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE)
        {
            let _ = run.delete_value(RUN_NAME);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_old_hotkey_is_understood() {
        for (old, new) in [
            ("alt+shift+v", "Alt+Shift+KeyV"),
            ("ctrl+alt+m", "Ctrl+Alt+KeyM"),
            ("win+1", "Super+Digit1"),
            ("f8", "F8"),
            ("ctrl+f12", "Ctrl+F12"),
            ("ctrl+prior", "Ctrl+PageUp"),
            ("shift+grave", "Shift+Backquote"),
            ("f", "KeyF"),
        ] {
            assert_eq!(hotkey(old).as_deref(), Some(new), "{old}");
        }
        for broken in ["", "ctrl", "ctrl+", "ctrl+f13", "ctrl+é"] {
            assert_eq!(hotkey(broken), None, "{broken}");
        }
    }

    #[test]
    fn old_settings_are_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mic_config.json");
        let text = r#"{"hotkey":"alt+shift+v","mic_name":"ไมค์","show_osd":false,"close_to_tray":true,"language":"en"}"#;
        std::fs::write(&file, text).unwrap();
        let settings = read(&file).unwrap();
        assert_eq!(settings.hotkey, "Alt+Shift+KeyV");
        assert_eq!(settings.mic.name.as_deref(), Some("ไมค์"));
        assert!(!settings.notice && settings.keep_running && settings.auto_update);
        assert_eq!(settings.language, Language::En);
        std::fs::write(&file, r#"{"hotkey":"???"}"#).unwrap();
        assert_eq!(read(&file).unwrap(), Settings::default());
        assert_eq!(read(&dir.path().join("none")), None);
    }
}

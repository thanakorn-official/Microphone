use crate::audio::Choice;
use serde::{Deserialize, Serialize};

pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+KeyM";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Th,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Modifiers and one key by its place on the keyboard, like `Alt+Shift+KeyV`.
    pub hotkey: String,
    pub mic: Choice,
    /// The notice on the screen after each switch.
    pub notice: bool,
    /// Closing the window leaves the hotkey working from the tray.
    pub keep_running: bool,
    pub auto_update: bool,
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.into(),
            mic: Choice::default(),
            notice: true,
            keep_running: true,
            auto_update: true,
            language: Language::default(),
        }
    }
}

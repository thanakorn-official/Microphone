#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Microphone: one hotkey that mutes and unmutes the microphone, from any screen.

mod audio;
mod old;
mod osd;
mod settings;

use audio::{Audio, Choice, Mic, Order};
use noah_kit::selfupdate::{self, After, SelfUpdate, State};
use noah_kit::together;
use noah_kit::{HIDDEN_ARG, autostart, card, files, window};
use old::Old;
use osd::{Kind, Osd};
use serde::Serialize;
use settings::{Language, Settings};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Windows starts the program under this name. Only what people see lost its "NOAH", so that copies from
/// before 2.1.0 keep what they have.
const PRODUCT: &str = "NOAH Microphone";
const TRAY: &str = "microphone";
/// Tells the window to read the overview again.
const CHANGED: &str = "microphone://changed";
/// How often a hotkey another program holds is tried again.
const TRY_AGAIN: Duration = Duration::from_secs(4);

/// What went wrong, as the window words it.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Problem {
    Hotkey,
    Disk,
    OldStays,
}

type Answer = Result<(), Problem>;

struct App {
    file: PathBuf,
    settings: Mutex<Settings>,
    mic: Mutex<Mic>,
    /// Whether the hotkey is ours. Not while it is being chosen, or while another program has it.
    hotkey_works: Mutex<bool>,
    choosing: Mutex<bool>,
    osd: Osd,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    fn change(&self, change: impl FnOnce(&mut Settings)) -> Answer {
        let mut settings = lock(&self.settings);
        let mut new = settings.clone();
        change(&mut new);
        files::save(&self.file, &new).map_err(|_| Problem::Disk)?;
        *settings = new;
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    mic: Mic,
    settings: Settings,
    hotkey_works: bool,
    start_with_windows: bool,
    /// Version 1 is still installed.
    old: bool,
    version: String,
}

#[tauri::command(async)]
fn overview(app: AppHandle, state: tauri::State<'_, App>) -> Overview {
    Overview {
        mic: lock(&state.mic).clone(),
        settings: state.settings(),
        hotkey_works: *lock(&state.hotkey_works),
        start_with_windows: autostart::is_on(PRODUCT),
        old: old::find().is_some(),
        version: app.package_info().version.to_string(),
    }
}

/// Opens the page of Windows that lists the microphones, also those that are switched off.
#[tauri::command(async)]
fn sound_settings() {
    let _ = std::process::Command::new("explorer.exe")
        .arg("ms-settings:sound")
        .spawn();
}

#[tauri::command]
fn toggle(audio: tauri::State<'_, Audio>) {
    audio.send(Order::Toggle);
}

#[tauri::command(async)]
fn choose_mic(state: tauri::State<'_, App>, audio: tauri::State<'_, Audio>, id: String) -> Answer {
    let device = lock(&state.mic)
        .devices
        .iter()
        .find(|device| device.id == id)
        .cloned();
    let Some(device) = device else { return Ok(()) };
    let choice = Choice {
        id: Some(device.id),
        name: Some(device.name),
    };
    state.change(|settings| settings.mic = choice.clone())?;
    audio.send(Order::Choose(choice));
    Ok(())
}

/// While a new hotkey is being pressed the old one must reach the window instead of the microphone.
#[tauri::command(async)]
fn choose_hotkey(app: AppHandle, state: tauri::State<'_, App>, choosing: bool) {
    *lock(&state.choosing) = choosing;
    if choosing {
        let _ = app.global_shortcut().unregister_all();
        *lock(&state.hotkey_works) = false;
    } else {
        take_hotkey(&app);
    }
}

#[tauri::command(async)]
fn set_hotkey(app: AppHandle, state: tauri::State<'_, App>, hotkey: String) -> Answer {
    hotkey.parse::<Shortcut>().map_err(|_| Problem::Hotkey)?;
    state.change(|settings| settings.hotkey = hotkey)?;
    *lock(&state.choosing) = false;
    take_hotkey(&app);
    Ok(())
}

#[tauri::command(async)]
fn save_options(
    app: AppHandle,
    state: tauri::State<'_, App>,
    notice: bool,
    keep_running: bool,
    auto_update: bool,
    language: Language,
) -> Answer {
    state.change(|settings| {
        settings.notice = notice;
        settings.keep_running = keep_running;
        settings.auto_update = auto_update;
        settings.language = language;
    })?;
    show_in_tray(&app);
    Ok(())
}

#[tauri::command(async)]
fn set_start_with_windows(on: bool) -> Answer {
    autostart::set(PRODUCT, on).map_err(|_| Problem::Disk)
}

/// Removes version 1 and takes over its place at sign-in.
#[tauri::command(async)]
fn remove_old(app: AppHandle) -> Answer {
    let Some(old) = old::find() else {
        return Ok(());
    };
    let started = Old::starts_with_windows();
    if !old.remove() {
        return Err(Problem::OldStays);
    }
    if started {
        autostart::set(PRODUCT, true).map_err(|_| Problem::Disk)?;
    }
    take_hotkey(&app);
    Ok(())
}

#[tauri::command]
fn self_update_state(updater: tauri::State<'_, SelfUpdate>) -> State {
    updater.state()
}

#[tauri::command]
async fn self_update_check(app: AppHandle, updater: tauri::State<'_, SelfUpdate>) -> Answer {
    let download = app.state::<App>().settings().auto_update;
    updater.check(&app, download).await;
    Ok(())
}

#[tauri::command]
async fn self_update_install(app: AppHandle, updater: tauri::State<'_, SelfUpdate>) -> Answer {
    updater.check(&app, true).await;
    updater.install(&app, After::Show);
    Ok(())
}

/// Registers the saved hotkey, unless one is being chosen right now.
fn take_hotkey(app: &AppHandle) {
    let state = app.state::<App>();
    if *lock(&state.choosing) {
        return;
    }
    let keys = app.global_shortcut();
    let _ = keys.unregister_all();
    let works = keys
        .on_shortcut(state.settings().hotkey.as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<Audio>().send(Order::Toggle);
            }
        })
        .is_ok();
    let before = std::mem::replace(&mut *lock(&state.hotkey_works), works);
    if before != works {
        let _ = app.emit(CHANGED, ());
    }
}

struct Words {
    on: &'static str,
    off: &'static str,
    none: &'static str,
    mute: &'static str,
    unmute: &'static str,
    open: &'static str,
    quit: &'static str,
}

fn words(language: Language) -> Words {
    match language {
        Language::Th => Words {
            on: "เปิดไมค์แล้ว",
            off: "ปิดไมค์แล้ว",
            none: "ไม่พบไมโครโฟน",
            mute: "ปิดไมค์",
            unmute: "เปิดไมค์",
            open: "เปิดหน้าต่าง",
            quit: "ออกจากโปรแกรม",
        },
        Language::En => Words {
            on: "Microphone on",
            off: "Microphone muted",
            none: "No microphone found",
            mute: "Mute",
            unmute: "Unmute",
            open: "Open window",
            quit: "Quit",
        },
    }
}

/// The microphone changed, by this program or by another.
fn on_mic(app: &AppHandle, mic: Mic, switched: bool) {
    let state = app.state::<App>();
    let settings = state.settings();
    if switched && settings.notice {
        let words = words(settings.language);
        match &mic.current {
            Some(device) if mic.muted => state.osd.show(Kind::Off, words.off, &device.name),
            Some(device) => state.osd.show(Kind::On, words.on, &device.name),
            None => state.osd.show(Kind::None, words.none, ""),
        }
    }
    *lock(&state.mic) = mic;
    show_in_tray(app);
    let _ = app.emit(CHANGED, ());
}

fn show_in_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return;
    };
    let state = app.state::<App>();
    let language = state.settings().language;
    let words = words(language);
    let mic = lock(&state.mic).clone();
    let (icon, text): (Image, _) = match &mic.current {
        None => (
            tauri::include_image!("icons/tray-none.png"),
            words.none.to_string(),
        ),
        Some(device) if mic.muted => (
            tauri::include_image!("icons/tray-off.png"),
            format!("{}\n{}", words.off, device.name),
        ),
        Some(device) => (
            tauri::include_image!("icons/tray-on.png"),
            format!("{}\n{}", words.on, device.name),
        ),
    };
    let _ = tray.set_icon(Some(icon));
    together::say(&text);
    let _ = tray.set_tooltip(Some(text));
    if let Ok(menu) = tray_menu(app, language, &mic) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn show_window(app: &AppHandle) {
    let app = app.clone();
    // Not on the thread that handles events: making a webview there would wait for itself.
    tauri::async_runtime::spawn(async move {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        let _ = window::open(|| {
            WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
                .title("Microphone")
                .inner_size(400.0, 752.0)
                .resizable(false)
                .maximizable(false)
                .zoom_hotkeys_enabled(true)
                .center()
                .build()
        });
    });
}

fn quit(app: &AppHandle) {
    if app.state::<App>().settings().auto_update {
        app.state::<SelfUpdate>().install_quietly(app, After::Quit);
    }
    app.exit(0);
}

fn tray_menu(app: &AppHandle, language: Language, mic: &Mic) -> tauri::Result<Menu<tauri::Wry>> {
    let words = words(language);
    let switch = if mic.muted { words.unmute } else { words.mute };
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "switch", switch, mic.current.is_some(), None::<&str>)?,
            &MenuItem::with_id(app, "open", words.open, true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", words.quit, true, None::<&str>)?,
        ],
    )
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY)
        .icon(tauri::include_image!("icons/tray-none.png"))
        .menu(&tray_menu(
            app,
            app.state::<App>().settings().language,
            &Mic::default(),
        )?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "switch" => app.state::<Audio>().send(Order::Toggle),
            "open" => show_window(app),
            "quit" => quit(app),
            _ => {}
        })
        // The wheel button switches the microphone at once, without the card.
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                let app = tray.app_handle();
                match button {
                    MouseButton::Left => card::toggle(app, rect),
                    MouseButton::Middle => app.state::<Audio>().send(Order::Toggle),
                    MouseButton::Right => {}
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(
            |app, args, _| match together::order(&args) {
                together::Order::Window => show_window(app),
                together::Order::Card(icon) => card::toggle(app, icon),
                together::Order::Quit => quit(app),
            },
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(SelfUpdate::default())
        .invoke_handler(tauri::generate_handler![
            card::card_fit,
            card::card_close,
            overview,
            toggle,
            sound_settings,
            choose_mic,
            choose_hotkey,
            set_hotkey,
            save_options,
            set_start_with_windows,
            remove_old,
            self_update_state,
            self_update_check,
            self_update_install
        ])
        .setup(|app| {
            let app = app.handle();
            let file = app.path().app_local_data_dir()?.join("settings.json");
            let settings = if file.exists() {
                files::load(&file)
            } else {
                let taken = old::find()
                    .and_then(|old| old.settings())
                    .unwrap_or_default();
                let _ = files::save(&file, &taken);
                taken
            };
            let choice = settings.mic.clone();
            app.manage(App {
                file,
                settings: Mutex::new(settings),
                mic: Mutex::default(),
                hotkey_works: Mutex::new(false),
                choosing: Mutex::new(false),
                osd: Osd::start(),
            });
            tray(app)?;
            together::follow(app, TRAY, "microphone");
            let handle = app.clone();
            app.manage(audio::start(choice, move |mic, switched| {
                on_mic(&handle, mic, switched)
            }));
            take_hotkey(app);
            let handle = app.clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(TRY_AGAIN);
                    if !*lock(&handle.state::<App>().hotkey_works) {
                        take_hotkey(&handle);
                    }
                }
            });
            let hidden = std::env::args().any(|arg| arg == HIDDEN_ARG);
            if !(selfupdate::came_back_hidden(app) || hidden) {
                show_window(app);
            }
            selfupdate::watch(app, |app| app.state::<App>().settings().auto_update);
            Ok(())
        })
        .on_window_event(|window, event| {
            if card::on_window_event(window, event) {
                return;
            }
            if let WindowEvent::Destroyed = event {
                let app = window.app_handle();
                let state = app.state::<App>();
                // Closed in the middle of choosing a hotkey: the old one goes on.
                *lock(&state.choosing) = false;
                take_hotkey(app);
                let settings = state.settings();
                if !settings.keep_running {
                    quit(app);
                } else if settings.auto_update {
                    app.state::<SelfUpdate>().install_quietly(app, After::Hide);
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Microphone could not start");
    app.run(|_, event| {
        // The last window closing is not the end: the hotkey works until "Quit".
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}

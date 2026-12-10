mod app_icon;
mod commands;
mod diagnostics;
mod i18n;
mod lru;
mod providers;
mod storage;
mod win32;

use parking_lot::RwLock;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

use i18n::{Lang, Text, tr};
use storage::db::Db;
use storage::settings::Settings;
use win32::sentinel::{self, SentinelEvent};
use win32::taskbar;
use win32::window_manager;

const TRAY_ID: &str = "lucent-safe-tray";

pub struct AppState {
    pub db: Db,
    pub settings: RwLock<Settings>,
}

/// Restore the native taskbar and exit cleanly.
pub fn restore_and_quit(app: &AppHandle, reason: &str) {
    win32::exit_log(&format!("quit: {reason}"));
    win32::arm_exit_watchdog();
    taskbar::restore_for_exit();
    app.exit(0);
}

/// Emergency hotkey (Ctrl+Alt+Shift+R): restore taskbar, persist "native", re-center dock.
fn emergency_restore(app: &AppHandle) {
    taskbar::restore();
    let state = app.state::<AppState>();
    {
        let mut settings = state.settings.write();
        settings.taskbar_mode = "native".into();
        settings.position = "bottom".into();
        settings.monitor = None;
        settings.monitor_pinned = false;
        settings.window_overlap = "float".into();
        settings.sanitize();
        let _ = settings.save(&state.db);
    }
    let settings = state.settings.read().clone();
    let lang = Lang::parse(&settings.language);
    let _ = app.emit("settings:changed", &settings);
    window_manager::relayout_and_broadcast(app);
    window_manager::push_toast(
        app,
        serde_json::json!({
            "id": "emergency-restore",
            "title": tr(lang, Text::ToastTaskbarRestored),
            "subtitle": tr(lang, Text::ToastTaskbarRestoredSub),
            "kind": "system",
        }),
    );
}

fn tray_menu(app: &AppHandle, lang: Lang) -> tauri::Result<Menu<tauri::Wry>> {
    let settings_item = MenuItem::with_id(app, "settings", tr(lang, Text::TraySettings), true, None::<&str>)?;
    let widgets_item = MenuItem::with_id(app, "picker", tr(lang, Text::TrayAddWidgets), true, None::<&str>)?;
    let restore_item = MenuItem::with_id(app, "restore", tr(lang, Text::TrayRestore), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", tr(lang, Text::TrayRestoreQuit), true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&widgets_item, &settings_item, &separator, &restore_item, &quit_item])
}

fn build_tray(app: &AppHandle, lang: Lang) -> tauri::Result<()> {
    let menu = tray_menu(app, lang)?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID).tooltip("Lucent Safe Edition").menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder
        .on_menu_event(|app, event| match event.id().as_ref() {
            label @ ("settings" | "picker") => {
                if let Err(err) = window_manager::open_modal(app, label, None) {
                    eprintln!("[lucent-safe] {err}");
                }
            }
            "restore" => emergency_restore(app),
            "quit" => restore_and_quit(app, "tray menu quit"),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn refresh_tray_language(app: &AppHandle, language: &str) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    match tray_menu(app, Lang::parse(language)) {
        Ok(menu) => {
            let _ = tray.set_menu(Some(menu));
        }
        Err(err) => eprintln!("[lucent-safe] could not rebuild the tray menu: {err}"),
    }
}

pub fn run() {
    diagnostics::mark_start();
    #[cfg(not(feature = "custom-protocol"))]
    {
        let vite_up = [
            std::net::SocketAddr::from(([127, 0, 0, 1], 1420)),
            std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 1420)),
        ]
        .iter()
        .any(|addr| std::net::TcpStream::connect_timeout(addr, std::time::Duration::from_millis(500)).is_ok());
        if !vite_up {
            return;
        }
    }

    // Refuse to start if another instance of Lucent Safe Edition owns the session mutex.
    let Some(instance_guard) = win32::acquire_single_instance() else {
        return;
    };

    win32::install_crash_guards();
    taskbar::init();
    win32::guardian::spawn();

    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(6)
        .thread_name("lucent-safe-async")
        .enable_all()
        .build()
    else {
        win32::exit_log("fatal: failed to build Tokio async runtime; exiting without modifying taskbar");
        return;
    };
    tauri::async_runtime::set(runtime.handle().clone());

    let db = match Db::open() {
        Ok(db) => db,
        Err(err) => {
            win32::exit_log(&format!("fatal: could not open local database: {err}; leaving taskbar untouched"));
            return;
        }
    };
    let settings = Settings::load(&db);
    let build_output = std::env::current_exe()
        .map(|p| {
            p.components()
                .any(|c| c.as_os_str().eq_ignore_ascii_case("target") || c.as_os_str().eq_ignore_ascii_case("debug"))
        })
        .unwrap_or(true);
    if settings.launch_at_login && !build_output {
        let _ = win32::set_launch_at_login(true);
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(AppState {
            db,
            settings: RwLock::new(settings),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::get_dock_layout,
            commands::set_hit_regions,
            commands::overlay_ready,
            commands::snap_dock_to_cursor,
            commands::set_dock_position,
            commands::set_taskbar_mode,
            commands::restore_taskbar_and_quit,
            commands::open_window,
            commands::close_window,
            commands::push_toast,
            commands::toast_take_pending,
            commands::toast_idle,
            commands::set_telemetry_demand,
            commands::get_wallpaper_info,
            commands::get_wallpaper_image,
            commands::user_display_name,
            commands::list_apps,
            commands::pin_app,
            commands::unpin_app,
            commands::pin_paths,
            commands::pick_program,
            commands::get_app_icon,
            commands::activate_window,
            commands::launch_app,
            commands::open_files_with,
            commands::open_target,
            commands::search_installed_apps,
            commands::audio_state,
            commands::audio_set_volume,
            commands::audio_step,
            commands::audio_set_mute,
            commands::audio_set_device,
            commands::get_audio_sessions,
            commands::set_app_volume,
            commands::set_app_mute,
            commands::get_tray_icons,
            commands::tray_icon_action,
            commands::complete_path,
            commands::open_path,
            commands::get_brightness,
            commands::set_brightness,
            commands::media_state,
            commands::media_command,
            commands::media_pause,
            commands::set_radio,
            commands::set_hotspot,
            commands::power_action,
            commands::open_winx_item,
            commands::get_app_window_previews,
            commands::focus_app_window,
            commands::close_app_window,
            commands::keyboard_layouts,
            commands::set_keyboard_layout,
            commands::notify_native,
            commands::list_local_events,
            commands::add_local_event,
            commands::delete_local_event,
            commands::get_layout,
            commands::save_layout,
            commands::get_note,
            commands::save_note,
            commands::list_todos,
            commands::add_todo,
            commands::set_todo_done,
            commands::delete_todo,
            commands::clear_done_todos,
            commands::media_seek,
            commands::system_details,
            commands::mic_state,
            commands::mic_set_mute,
            commands::top_processes,
            commands::sun_times,
            commands::usb_drives,
            commands::usb_eject,
            commands::wifi_networks,
            commands::wifi_connect,
            commands::wifi_disconnect,
            commands::bluetooth_devices,
            commands::bluetooth_nearby,
            commands::bluetooth_pair,
            commands::virtual_desktops,
            commands::switch_desktop,
            commands::app_window_command,
            commands::set_live_thumbnails,
            commands::bug_report_snapshot,
            commands::save_bug_report,
            commands::report_client_error,
            commands::report_action,
            commands::export_recipe,
            commands::search_hotkey_status,
            commands::launch_new_window,
            commands::set_dock_icon_rects,
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) => {
                if window_manager::is_dock_label(window.label()) {
                    commands::record_user_dropped_paths(paths);
                }
            }
            WindowEvent::CloseRequested { api, .. } => {
                if window_manager::modal_spec(window.label(), Lang::En).is_none() {
                    api.prevent_close();
                    restore_and_quit(
                        window.app_handle(),
                        &format!("close requested on the {} window", window.label()),
                    );
                }
            }
            WindowEvent::Destroyed if window.label() == "toast" => {
                window_manager::on_toast_destroyed(window.app_handle());
            }
            WindowEvent::Destroyed => {
                if window_manager::modal_spec(window.label(), Lang::En).is_some() {
                    window_manager::on_modal_destroyed(window.label());
                }
            }
            _ => {}
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let settings = handle.state::<AppState>().settings.read().clone();

            win32::appbar::repair_from_persisted();
            win32::sentinel::set_search_hotkey(settings.search_hotkey);

            window_manager::layout_windows(&handle);
            if let Some(window) = handle.get_webview_window("dock") {
                window_manager::prepare_overlay(&window);
            }
            let ready_handle = handle.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(30));
                if !window_manager::dock_reported() {
                    win32::exit_log("the dock page did not come up within 30 s: the taskbar is left untouched");
                }
                let h = ready_handle.clone();
                let _ = ready_handle.run_on_main_thread(move || window_manager::mark_overlay_ready(&h, "dock"));
            });

            let sentinel_handle = handle.clone();
            sentinel::start(Box::new(move |event| match event {
                SentinelEvent::EmergencyRestore => {
                    diagnostics::action("hotkey", "Ctrl+Alt+Shift+R: taskbar restored");
                    emergency_restore(&sentinel_handle)
                }
                SentinelEvent::SessionEnding => {
                    win32::exit_log("session ending (logoff / shutdown)");
                    taskbar::restore();
                }
                SentinelEvent::CloseRequested => restore_and_quit(&sentinel_handle, "WM_CLOSE on sentinel"),
                SentinelEvent::TaskbarRecreated => {
                    diagnostics::action("system", "Explorer restarted (taskbar recreated)");
                    taskbar::reapply();
                    win32::appbar::explorer_restarted();
                }
                SentinelEvent::SystemResumed => {
                    diagnostics::action("system", "Windows resumed from sleep");
                    taskbar::reapply();
                    window_manager::relayout_and_broadcast(&sentinel_handle);
                }
                SentinelEvent::WallpaperChanged => {
                    let _ = window_manager::emit_to_docks(&sentinel_handle, "wallpaper:changed", ());
                }
                SentinelEvent::SearchHotkey => {
                    diagnostics::action("hotkey", "search hotkey");
                    let h = sentinel_handle.clone();
                    std::thread::spawn(move || window_manager::summon_search(&h));
                }
                SentinelEvent::DevicesChanged => {
                    let _ = window_manager::emit_to_docks(&sentinel_handle, "usb:changed", ());
                }
                SentinelEvent::BrightnessChanged(percent) => {
                    let _ = sentinel_handle.emit("brightness:changed", percent);
                }
                SentinelEvent::ForegroundChanged(hwnd) => {
                    win32::window_anim::remember_bounds(windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void));
                    window_manager::notify_foreground_changed();
                    let _ = window_manager::emit_to_docks(&sentinel_handle, "apps:foreground", hwnd as i64);
                }
                SentinelEvent::MinimizeStart(hwnd) => {
                    win32::window_anim::on_external_minimize(hwnd);
                }
                SentinelEvent::MinimizeEnd(hwnd) => {
                    win32::window_anim::on_external_restore(hwnd);
                }
            }));

            win32::window_anim::set_config(
                settings.window_animation_enabled,
                &settings.window_animation_style,
                &settings.window_animation_speed,
            );
            win32::os::set_eco_setting(settings.eco_mode);
            window_manager::start_hit_testing();
            window_manager::start_fullscreen_watch(handle.clone());
            win32::memory::start();
            win32::media_smtc::start(handle.clone());
            win32::audio::start(handle.clone());
            if let Some(pins) = handle
                .state::<AppState>()
                .db
                .kv_get("pinned_apps")
                .and_then(|j| serde_json::from_str(&j).ok())
            {
                win32::apps_enum::set_pins(pins);
            }
            let snapshot = handle
                .state::<AppState>()
                .db
                .kv_get("app_index")
                .and_then(|json| serde_json::from_str(&json).ok())
                .unwrap_or_default();
            let index_handle = handle.clone();
            win32::app_search::start(snapshot, move |hits| {
                if let Ok(json) = serde_json::to_string(hits) {
                    let _ = index_handle.state::<AppState>().db.kv_set("app_index", &json);
                }
                let _ = index_handle.emit("apps-index-updated", hits.len());
            });
            win32::telemetry::start(handle.clone());
            build_tray(&handle, Lang::parse(&settings.language))?;
            app_icon::apply(&handle);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("build lucent safe edition");

    app.run(|_app, event| {
        if let RunEvent::ExitRequested { .. } | RunEvent::Exit = event {
            if matches!(event, RunEvent::Exit) {
                win32::exit_log("run loop exit");
                sentinel::stop();
            }
            win32::arm_exit_watchdog();
            taskbar::restore_for_exit();
        }
    });

    taskbar::restore();
    runtime.shutdown_background();
    drop(instance_guard);
}

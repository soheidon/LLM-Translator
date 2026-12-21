mod commands;
mod config;
mod history;
#[cfg(target_os = "windows")]
mod keyboard_hook;
#[cfg(target_os = "macos")]
mod keyboard_hook_macos;
mod providers;
mod shortcuts;
mod translator;
mod tray;

use commands::AppState;
use shortcuts::ShortcutRegistrationReport;
use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_plugin = {
        #[cfg(debug_assertions)]
        {
            // Keep `tauri dev` usable when the app cannot write to the OS log directory.
            tauri_plugin_log::Builder::default()
                .clear_targets()
                .target(tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Stdout,
                ))
        }
        #[cfg(not(debug_assertions))]
        {
            tauri_plugin_log::Builder::default()
        }
    };

    let builder = tauri::Builder::default()
        .plugin(log_plugin.build())
        .plugin(tauri_plugin_global_shortcut::Builder::default().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            println!("[single-instance] second instance detected, activating existing window");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));

    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());

    builder
        .setup(|app| {
            // Load config
            let app_config = config::load_config();

            // Register state
            app.manage(AppState {
                config: Mutex::new(app_config),
                shortcut_status: Mutex::new(ShortcutRegistrationReport::default()),
            });

            // Setup system tray
            tray::setup_tray(app)?;

            // Apply always_on_top from config
            {
                let state = app.state::<AppState>();
                let always = state.config.lock().unwrap().general.always_on_top;
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.set_always_on_top(always);
                }
            }

            // Remember main window for tray restore (before it may be hidden)
            // and apply start_minimized from config (or hide on auto-start)
            {
                if let Some(window) = app.get_webview_window("main") {
                    tray::remember_main_window(window.clone());
                }
                let startup_labels: Vec<String> = app.webview_windows().keys().map(|k| k.to_string()).collect();
                println!("[startup] available webview windows after setup: {:?}", startup_labels);
                let state = app.state::<AppState>();
                let is_auto_start = std::env::args().any(|a| a == "--auto-start");
                let should_hide = is_auto_start || state.config.lock().unwrap().general.start_minimized;
                if should_hide {
                    if let Some(window) = app.get_webview_window("main") {
                        if let Err(e) = window.hide() {
                            eprintln!("[startup] failed to hide main window: {e}");
                        } else if is_auto_start {
                            println!("[startup] auto-start detected; main window hidden");
                        } else {
                            println!("[startup] start_minimized=true; main window hidden");
                        }
                    } else {
                        eprintln!("[startup] main window not found for start_minimized");
                    }
                }
            }

            // Start global keyboard hook for double Ctrl+C detection (OS-wide, like DeepL)
            let handle = app.handle().clone();
            let shortcut_cfg = {
                let state = app.state::<AppState>();
                let cfg = state.config.lock().unwrap().shortcut.clone();
                cfg
            };
            #[cfg(target_os = "windows")]
            if shortcut_cfg.double_copy_enabled {
                println!("[keyboard_hook] double_copy_enabled=true, threshold={}ms → starting global hook", shortcut_cfg.double_copy_threshold_ms);
                keyboard_hook::start_global_hook(handle.clone(), shortcut_cfg.double_copy_threshold_ms);
            } else if !shortcut_cfg.double_copy_enabled {
                println!("[keyboard_hook] double_copy_enabled=false → hook not started (enable in settings and restart)");
            }

            #[cfg(target_os = "macos")]
            if shortcut_cfg.double_copy_enabled {
                println!("[keyboard_hook_macos] double_copy_enabled=true, threshold={}ms → starting CGEventTap", shortcut_cfg.double_copy_threshold_ms);
                keyboard_hook_macos::start_global_hook(handle.clone(), shortcut_cfg.double_copy_threshold_ms);
            } else {
                println!("[keyboard_hook_macos] double_copy_enabled=false → CGEventTap not started");
            }

            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            if shortcut_cfg.double_copy_enabled {
                println!("[keyboard_hook] double-copy is not supported on this platform");
            }

            let report = shortcuts::register_startup_shortcuts(&handle, &shortcut_cfg);
            *app.state::<AppState>().shortcut_status.lock().unwrap() = report;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::get_platform,
            commands::get_shortcut_status,
            commands::update_shortcuts,
            commands::check_accessibility_permission,
            commands::open_accessibility_settings,
            commands::get_providers,
            commands::save_provider,
            commands::test_connection,
            commands::translate,
            commands::get_history,
            commands::delete_history,
            commands::clear_all_history,
            commands::get_modes,
            commands::get_languages,
            commands::check_env_var,
            commands::set_user_env_var,
            commands::list_ollama_models,
            commands::window_minimize,
            commands::window_maximize,
            commands::window_close,
            commands::focus_window,
            commands::focus_main_window,
            commands::set_always_on_top,
            commands::start_drag,
            commands::set_auto_launch,
            commands::get_auto_launch_status,
            commands::open_google_translate,
            commands::set_google_translate_visible,
            commands::google_translate_back,
            commands::google_translate_forward,
            commands::google_translate_reload,
            commands::google_translate_home,
            commands::get_google_translate_url,
            commands::set_google_translate_text,
            commands::debug_google_translate_dom,
            commands::open_chatgpt_translate,
            commands::set_chatgpt_translate_visible,
            commands::chatgpt_translate_back,
            commands::chatgpt_translate_forward,
            commands::chatgpt_translate_reload,
            commands::chatgpt_translate_home,
            commands::get_chatgpt_translate_url,
            commands::set_chatgpt_translate_text,
            commands::set_chatgpt_translate_languages,
            commands::debug_chatgpt_translate_dom,
            commands::debug_chatgpt_translate_html_css,
            commands::set_chatgpt_console_log_enabled,
            commands::get_chatgpt_translate_console_log,
            commands::get_language_debug_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

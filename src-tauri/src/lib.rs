use tauri::Manager;

mod commands;
mod credentials;
mod decay;
mod enrichment;
mod games_store;
mod library;
mod persistence;
mod preferences;
mod steam;
mod telemetry;
mod touch_keyboard;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // In dev builds, clear inherited AppImage env vars so Tauri's runtime
    // does not misidentify the dev binary as an AppImage. Context: when the
    // developer launches `pnpm run tauri:dev` from inside an AppImage-based
    // terminal (BetterAgentTerminal, Warp AppImage, etc.), APPIMAGE /
    // APPDIR leak into the child process's environment. Tauri's Env struct
    // reads them at init and assumes "this process is the AppImage at
    // $APPIMAGE" — so tauri-plugin-process::restart() then spawns the
    // parent terminal instead of the dev binary. Production AppImage runs
    // are unaffected because AppRun sets these variables to the correct
    // maida path before our code runs.
    #[cfg(debug_assertions)]
    {
        std::env::remove_var("APPIMAGE");
        std::env::remove_var("APPDIR");
        std::env::remove_var("ARGV0");
        std::env::remove_var("OWD");
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // A second launch hands over to the running window.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let base = persistence::app_data_dir(app.handle());
            persistence::ensure_dir(&base);
            commands::session_log::prune_session_log(&base);

            // Fire-and-forget telemetry ping
            let telemetry_base = base.clone();
            tauri::async_runtime::spawn(async move {
                telemetry::send_launch_ping(&telemetry_base).await;
            });

            // Enable touch keyboard focus tracking (Windows only)
            touch_keyboard::enable_focus_tracking();

            // Show window after setup completes (avoids white flash)
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Data persistence
            commands::data::get_data,
            commands::data::save_data,
            commands::data::reset_games_data,
            // Showcase & Warehouse
            commands::showcase::get_showcase,
            commands::showcase::save_showcase,
            commands::showcase::search_warehouse,
            commands::showcase::sample_warehouse,
            commands::showcase::reset_explore_limit,
            // Session log
            commands::session_log::append_session_log,
            commands::session_log::export_session_log,
            // Trace (append-only, never pruned)
            commands::trace::append_trace,
            commands::trace::export_trace,
            commands::trace::read_trace_page,
            // Window
            commands::window::minimize_window,
            commands::window::close_window,
            commands::window::get_app_version,
            commands::window::launch_game,
            // Steam
            commands::steam::check_steam_available,
            commands::steam::request_onboarding_sync,
            commands::steam::perform_background_snapshot,
            // Capsule/hero art (local Steam librarycache only, no network)
            commands::capsule::get_art,
            // Localized titles (local appinfo.vdf only, no network)
            commands::titles::get_localized_titles,
            // Official screenshots + microtrailer metadata (Maida 2.0 focus-expansion)
            commands::media::get_game_media,
            commands::media::get_screenshot,
            // IGDB
            commands::igdb::save_igdb_credentials,
            commands::igdb::load_igdb_credentials,
            commands::igdb::test_igdb_credentials,
            commands::igdb::clear_igdb_credentials,
            // License
            commands::license::save_license_key,
            commands::license::load_license_key,
            commands::license::check_license,
            // Telemetry
            telemetry::get_telemetry_enabled,
            telemetry::set_telemetry_enabled,
            // Preferences
            preferences::get_frozen_guard_duration,
            preferences::set_frozen_guard_duration,
            preferences::get_maida2_play_delay_seconds,
            preferences::set_maida2_play_delay_seconds,
            preferences::get_maida2_preview_audio,
            preferences::set_maida2_preview_audio,
            preferences::get_maida2_large_motion,
            preferences::set_maida2_large_motion,
            preferences::get_maida2_card_opacity,
            preferences::set_maida2_card_opacity,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Maida");
}

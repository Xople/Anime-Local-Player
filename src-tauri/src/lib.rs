mod commands;
mod db;
mod mpv;
mod thumbnails;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(mpv::controller::PlaybackSessions::default())
        .invoke_handler(tauri::generate_handler![
            commands::scanner::initialize_database,
            commands::scanner::pick_folder,
            commands::scanner::scan_folder,
            commands::scanner::import_folder,
            commands::scanner::rescan_folder,
            commands::scanner::get_folders,
            commands::scanner::get_videos,
            commands::scanner::remove_folder,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::pick_mpv_executable,
            commands::settings::test_mpv,
            commands::playback::play_video,
            commands::playback::get_playback_state,
            commands::playback::stop_playback,
            commands::playback::save_progress,
            commands::playback::reset_progress,
            commands::playback::mark_finished,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

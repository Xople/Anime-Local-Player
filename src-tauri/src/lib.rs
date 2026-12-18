mod commands;
mod db;
mod filler;
mod mpv;
mod phone;
mod process;
mod thumbnails;

use phone::{party, stream};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(mpv::controller::PlaybackSessions::default())
        .manage(phone::Sharing::default())
        .manage(commands::audio::NetflixAudio::default())
        .manage(party::Party::default())
        .manage(stream::Stream::default())
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                commands::video_page::close_all(window.app_handle());
                if let Some(provider) = window
                    .app_handle()
                    .get_webview_window(commands::provider::PROVIDER_WINDOW)
                {
                    let _ = provider.destroy();
                }
                let _ = tauri::async_runtime::block_on(phone::stop_phone(window.state()));
                let _ = tauri::async_runtime::block_on(stream::stop_stream(window.state()));
                let _ = tauri::async_runtime::block_on(party::stop_party(window.state()));
            }
        })
        .invoke_handler(main_only(tauri::generate_handler![
            commands::audio::start_netflix_audio,
            commands::audio::read_netflix_audio,
            commands::audio::stop_netflix_audio,
            commands::provider::open_netflix,
            commands::provider::netflix_playback,
            party::sync_room,
            party::party_qr,
            party::join_sync,
            commands::video_page::find_page_video,
            commands::video_page::cancel_page_video,
            stream::start_stream,
            stream::stop_stream,
            party::start_party,
            party::stop_party,
            phone::media::preview_episode,
            phone::phone_networks,
            phone::phone_status,
            phone::start_phone,
            phone::stop_phone,
            commands::scanner::initialize_database,
            commands::scanner::pick_folder,
            commands::scanner::scan_folder,
            commands::scanner::import_folder,
            commands::scanner::rescan_folder,
            commands::scanner::relink_folder,
            commands::artwork::get_series_poster,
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
        ]))
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn main_only<R: tauri::Runtime>(
    handler: impl Fn(tauri::ipc::Invoke<R>) -> bool,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool {
    move |invoke| {
        if invoke.message.webview().label() != "main" {
            invoke
                .resolver
                .reject("Desktop commands are only available in the main window.");
            return true;
        }
        handler(invoke)
    }
}

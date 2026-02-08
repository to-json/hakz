pub mod audio;
pub mod commands;
pub mod corpus;
pub mod dsp;
pub mod engine;
pub mod video;

use commands::*;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("hakz=debug".parse().unwrap()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            get_audio_devices,
            set_audio_device,
            start_audio,
            stop_audio,
            prepare_video,
            analyze_video,
            add_to_corpus,
            get_analysis_progress,
            save_project,
            load_project,
            start_engine,
            stop_engine,
            set_engine_params,
            get_frame,
            get_video_frame,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

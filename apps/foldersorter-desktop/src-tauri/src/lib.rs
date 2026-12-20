mod commands;

use commands::{app_info, history, preview, save_defaults, sort, undo, usage};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            save_defaults,
            preview,
            sort,
            undo,
            usage,
            history
        ])
        .run(tauri::generate_context!())
        .expect("failed to start FolderSorter");
}

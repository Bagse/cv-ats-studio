mod ai;
mod analysis;
mod commands;
mod error;
mod export;
mod extract;
mod fetch_offer;
mod models;
mod offers;
mod parser;
mod pdf_layout;
mod store;
mod templates;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::extract_cv,
            commands::parse_cv_text,
            commands::export_cv,
            commands::analyze_cv,
            commands::ai_status,
            commands::save_ai_key,
            commands::delete_ai_key,
            commands::ai_suggestions,
            commands::parse_offer_local,
            commands::match_offer,
            commands::fetch_offer_url,
            commands::ai_offer,
            commands::save_application,
            commands::list_applications,
            commands::get_application,
            commands::delete_application
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

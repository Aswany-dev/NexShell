#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;

use std::sync::Arc;

use state::AppState;
use tauri::Manager;
use tokio::sync::Mutex;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = dirs::data_dir()
                .map(|d| d.join("NexShell"))
                .unwrap_or_else(|| std::path::PathBuf::from(".nexshell-data"));
            let resources_dir = app
                .path()
                .resource_dir()
                .ok()
                .map(|r| r.join("resources").join("content"));
            let app_state = Arc::new(Mutex::new(AppState::initialize(data_dir, resources_dir)));
            app.manage(app_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::create_tab,
            commands::close_tab,
            commands::rename_tab,
            commands::save_workspace_layout,
            commands::execute_command,
            commands::analyze_input,
            commands::get_command_hover,
            commands::list_commands,
            commands::switch_distro,
            commands::reset_vfs,
            commands::vfs_list_dir,
            commands::vfs_stat,
            commands::vfs_read_preview,
            commands::vfs_create_file,
            commands::vfs_write_file,
            commands::vfs_mkdir,
            commands::vfs_rename,
            commands::vfs_delete,
            commands::vfs_search,
            commands::get_lesson_detail,
            commands::start_lesson_exercise,
            commands::start_lesson_challenge,
            commands::start_scenario,
            commands::record_lab_hint,
            commands::clear_active_lab,
            commands::submit_assessment,
            commands::get_due_review,
            commands::submit_review_answer,
            commands::verify_review_mini_task,
            commands::postpone_review,
            commands::get_retention_dashboard,
            commands::get_progress_report,
            commands::export_progress,
            commands::import_progress,
            commands::list_playground_scripts,
            commands::save_playground_script,
            commands::run_playground_script,
            commands::list_snapshots,
            commands::create_snapshot,
            commands::restore_snapshot,
            commands::delete_snapshot,
            commands::save_custom_challenge,
            commands::delete_custom_challenge,
            commands::export_custom_challenge,
            commands::import_custom_challenge,
            commands::list_plugins,
            commands::install_plugin,
            commands::toggle_plugin,
            commands::uninstall_plugin,
            commands::update_settings,
            commands::check_for_updates,
            commands::apply_available_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NexShell");
}

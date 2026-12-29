#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;
mod window_mode;

use std::sync::{Arc, Mutex as StdMutex};

use state::AppState;
use tauri::{Emitter, Manager, WindowEvent};
use tokio::sync::Mutex;
use window_mode::WindowFullscreenTracker;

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
            let window_tracker = Arc::new(StdMutex::new(WindowFullscreenTracker::default()));
            app.manage(app_state);
            app.manage(window_tracker);
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(
                event,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            ) {
                let Some(tracker) = window.try_state::<window_mode::SharedWindowTracker>() else {
                    return;
                };
                let is_fs = window.is_fullscreen().unwrap_or(false);
                let changed = tracker
                    .lock()
                    .ok()
                    .and_then(|mut t| t.handle_os_fullscreen_change(is_fs));
                if let Some(new_fs) = changed {
                    if !new_fs {
                        let _ = window.set_decorations(true);
                    }
                    let _ = window.emit(
                        "nexshell://fullscreen-changed",
                        serde_json::json!({ "is_fullscreen": new_fs }),
                    );
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap_state,
            commands::create_tab,
            commands::duplicate_tab,
            commands::close_tab,
            commands::rename_tab,
            commands::save_workspace_layout,
            commands::create_workspace,
            commands::switch_workspace,
            commands::rename_workspace,
            commands::delete_workspace,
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
            commands::vfs_move,
            commands::vfs_copy,
            commands::vfs_chmod,
            commands::vfs_chown,
            commands::vfs_create_symlink,
            commands::get_lesson_detail,
            commands::start_lesson_exercise,
            commands::start_lesson_challenge,
            commands::start_scenario,
            commands::list_troubleshooting_scenarios,
            commands::start_troubleshooting_scenario,
            commands::reset_troubleshooting_scenario,
            commands::exit_troubleshooting_scenario,
            commands::record_lab_hint,
            commands::clear_active_lab,
            commands::submit_assessment,
            commands::get_due_review,
            commands::submit_review_answer,
            commands::verify_review_mini_task,
            commands::postpone_review,
            commands::get_retention_dashboard,
            commands::get_adaptive_profile,
            commands::get_skill_tree,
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
            commands::get_system_monitor,
            commands::monitor_kill_process,
            commands::monitor_renice_process,
            commands::monitor_spawn_workload,
            commands::get_software_catalog,
            commands::software_preview_install,
            commands::software_install,
            commands::software_remove,
            commands::software_update,
            commands::get_daily_missions,
            commands::start_daily_mission,
            commands::set_user_title,
            commands::get_network_lab,
            commands::network_lab_run,
            commands::network_lab_preset,
            commands::list_script_studio_exercises,
            commands::verify_script_studio_exercise,
            commands::get_docker_lab,
            commands::docker_lab_run,
            commands::docker_lab_seed_sample,
            commands::get_ssh_lab,
            commands::ssh_lab_run,
            commands::ssh_lab_preset,
            commands::get_git_lab,
            commands::git_lab_run,
            commands::git_lab_setup_scenario,
            commands::git_lab_create_pr,
            commands::git_lab_merge_pr,
            commands::get_kernel_explorer,
            commands::list_incidents,
            commands::start_incident,
            window_mode::set_immersive_fullscreen,
            window_mode::get_window_fullscreen_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NexShell");
}

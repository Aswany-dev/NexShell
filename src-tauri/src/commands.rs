use std::sync::Arc;

use nexshell_academy::{CommandDoc, InputAnalysis, Lesson, ProgressSummary};
use nexshell_distro::DistroId;
use nexshell_updater::ApplyReport;
use tauri::State;
use tokio::sync::Mutex;

use crate::state::{
    ActiveLab, AppSettings, AppState, AssessmentSubmission, BootstrapState, ExecuteResponse,
    PlaygroundRunResponse, ProgressReport, TabSnapshot, UpdateCheckResponse, VfsDirListing,
    VfsFilePreview, VfsMutationResult, VfsNodeEntry, WorkspaceLayout,
};

pub type SharedState = Arc<Mutex<AppState>>;

#[tauri::command]
pub async fn get_bootstrap_state(state: State<'_, SharedState>) -> Result<BootstrapState, String> {
    state.lock().await.get_bootstrap_state()
}

#[tauri::command]
pub async fn create_tab(state: State<'_, SharedState>) -> Result<TabSnapshot, String> {
    let mut s = state.lock().await;
    let distro = s.settings.active_distro;
    Ok(s.create_tab_internal(distro))
}

#[tauri::command]
pub async fn close_tab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<Vec<TabSnapshot>, String> {
    state.lock().await.close_tab(&tab_id)
}

#[tauri::command]
pub async fn rename_tab(
    state: State<'_, SharedState>,
    tab_id: String,
    title: String,
) -> Result<TabSnapshot, String> {
    state.lock().await.rename_tab(&tab_id, &title)
}

#[tauri::command]
pub async fn save_workspace_layout(
    state: State<'_, SharedState>,
    layout: WorkspaceLayout,
) -> Result<WorkspaceLayout, String> {
    Ok(state.lock().await.save_workspace_layout(layout))
}

#[tauri::command]
pub async fn execute_command(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
) -> Result<ExecuteResponse, String> {
    state.lock().await.execute_command(&tab_id, &command)
}

#[tauri::command]
pub async fn analyze_input(
    state: State<'_, SharedState>,
    tab_id: String,
    line: String,
    cursor: usize,
) -> Result<InputAnalysis, String> {
    Ok(state.lock().await.analyze(&tab_id, &line, cursor))
}

#[tauri::command]
pub async fn get_command_hover(
    state: State<'_, SharedState>,
    command: String,
) -> Result<Option<CommandDoc>, String> {
    Ok(state.lock().await.get_command_hover(&command))
}

#[tauri::command]
pub async fn list_commands(state: State<'_, SharedState>) -> Result<Vec<CommandDoc>, String> {
    Ok(state.lock().await.list_commands())
}

#[tauri::command]
pub async fn switch_distro(
    state: State<'_, SharedState>,
    distro: String,
) -> Result<BootstrapState, String> {
    let id = DistroId::parse(&distro).ok_or_else(|| format!("Unknown distro: {}", distro))?;
    state.lock().await.switch_distro(id)
}

#[tauri::command]
pub async fn reset_vfs(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<TabSnapshot, String> {
    state.lock().await.reset_vfs(&tab_id)
}

#[tauri::command]
pub async fn vfs_list_dir(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    show_hidden: bool,
) -> Result<VfsDirListing, String> {
    state.lock().await.vfs_list_dir(&tab_id, &path, show_hidden)
}

#[tauri::command]
pub async fn vfs_stat(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
) -> Result<VfsNodeEntry, String> {
    state.lock().await.vfs_stat(&tab_id, &path)
}

#[tauri::command]
pub async fn vfs_read_preview(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
) -> Result<VfsFilePreview, String> {
    state.lock().await.vfs_read_preview(&tab_id, &path)
}

#[tauri::command]
pub async fn vfs_create_file(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    content: String,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_create_file(&tab_id, &path, &content)
}

#[tauri::command]
pub async fn vfs_write_file(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    content: String,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_write_file(&tab_id, &path, &content)
}

#[tauri::command]
pub async fn vfs_mkdir(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_mkdir(&tab_id, &path)
}

#[tauri::command]
pub async fn vfs_rename(
    state: State<'_, SharedState>,
    tab_id: String,
    old_path: String,
    new_path: String,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_rename(&tab_id, &old_path, &new_path)
}

#[tauri::command]
pub async fn vfs_delete(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    recursive: bool,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_delete(&tab_id, &path, recursive)
}

#[tauri::command]
pub async fn vfs_search(
    state: State<'_, SharedState>,
    tab_id: String,
    root_path: String,
    query: String,
    show_hidden: bool,
) -> Result<Vec<VfsNodeEntry>, String> {
    state
        .lock()
        .await
        .vfs_search(&tab_id, &root_path, &query, show_hidden)
}

#[tauri::command]
pub async fn get_lesson_detail(
    state: State<'_, SharedState>,
    lesson_id: String,
) -> Result<Lesson, String> {
    state.lock().await.get_lesson_detail(&lesson_id)
}

#[tauri::command]
pub async fn start_lesson_exercise(
    state: State<'_, SharedState>,
    tab_id: String,
    lesson_id: String,
    exercise_index: usize,
) -> Result<ActiveLab, String> {
    state
        .lock()
        .await
        .start_lab(&tab_id, &lesson_id, Some(exercise_index))
}

#[tauri::command]
pub async fn start_lesson_challenge(
    state: State<'_, SharedState>,
    tab_id: String,
    lesson_id: String,
) -> Result<ActiveLab, String> {
    state.lock().await.start_lab(&tab_id, &lesson_id, None)
}

#[tauri::command]
pub async fn start_scenario(
    state: State<'_, SharedState>,
    tab_id: String,
    scenario_id: String,
) -> Result<ActiveLab, String> {
    state.lock().await.start_scenario(&tab_id, &scenario_id)
}

#[tauri::command]
pub async fn record_lab_hint(state: State<'_, SharedState>) -> Result<u32, String> {
    state.lock().await.record_lab_hint()
}

#[tauri::command]
pub async fn clear_active_lab(state: State<'_, SharedState>) -> Result<(), String> {
    state.lock().await.clear_active_lab();
    Ok(())
}

#[tauri::command]
pub async fn submit_assessment(
    state: State<'_, SharedState>,
    lesson_id: String,
    answers: Vec<usize>,
) -> Result<AssessmentSubmission, String> {
    state.lock().await.submit_assessment(&lesson_id, &answers)
}

#[tauri::command]
pub async fn get_progress_report(state: State<'_, SharedState>) -> Result<ProgressReport, String> {
    Ok(state.lock().await.progress_report())
}

#[tauri::command]
pub async fn export_progress(state: State<'_, SharedState>) -> Result<String, String> {
    state.lock().await.export_progress_json()
}

#[tauri::command]
pub async fn import_progress(
    state: State<'_, SharedState>,
    raw_json: String,
) -> Result<ProgressSummary, String> {
    state.lock().await.import_progress_json(&raw_json)
}

#[tauri::command]
pub async fn list_playground_scripts(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<Vec<String>, String> {
    state.lock().await.list_playground_scripts(&tab_id)
}

#[tauri::command]
pub async fn save_playground_script(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    content: String,
) -> Result<VfsMutationResult, String> {
    state
        .lock()
        .await
        .save_playground_script(&tab_id, &path, &content)
}

#[tauri::command]
pub async fn run_playground_script(
    state: State<'_, SharedState>,
    tab_id: String,
    script: String,
    args: Vec<String>,
    trace: bool,
) -> Result<PlaygroundRunResponse, String> {
    state
        .lock()
        .await
        .run_playground_script(&tab_id, &script, args, trace)
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, SharedState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    Ok(state.lock().await.update_settings(settings))
}

#[tauri::command]
pub async fn check_for_updates(
    state: State<'_, SharedState>,
) -> Result<UpdateCheckResponse, String> {
    Ok(state.lock().await.check_for_updates().await)
}

#[tauri::command]
pub async fn apply_available_update(state: State<'_, SharedState>) -> Result<ApplyReport, String> {
    state.lock().await.apply_available_update().await
}

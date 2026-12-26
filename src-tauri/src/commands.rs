use std::sync::Arc;

use nexshell_academy::{CommandDoc, InputAnalysis, Lesson, ProgressSummary};
use nexshell_distro::DistroId;
use nexshell_updater::ApplyReport;
use tauri::State;
use tokio::sync::Mutex;

use crate::state::{
    ActiveLab, AppSettings, AppState, AssessmentSubmission, BootstrapState, ExecuteResponse,
    ProgressReport, TabSnapshot, UpdateCheckResponse,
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

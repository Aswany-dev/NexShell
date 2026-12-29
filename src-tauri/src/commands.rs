use std::sync::Arc;

use nexshell_academy::{
    ActiveReviewPrompt, ChallengeScenario, CommandDoc, InputAnalysis, Lesson, ProgressSummary,
    RetentionDashboard,
};
use nexshell_distro::DistroId;
use nexshell_shell::InstalledPlugin;
use nexshell_updater::ApplyReport;
use tauri::State;
use tokio::sync::Mutex;

use crate::state::{
    ActiveLab, AppSettings, AppState, AssessmentSubmission, BootstrapState, ExecuteResponse,
    PlaygroundRunResponse, ProgressReport, ReviewMiniTaskResult, ReviewSubmissionResult,
    SnapshotMeta, TabSnapshot, TerminalWorkspaceDef, UpdateCheckResponse, VfsDirListing,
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
pub async fn duplicate_tab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<TabSnapshot, String> {
    state.lock().await.duplicate_tab(&tab_id)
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
pub async fn create_workspace(
    state: State<'_, SharedState>,
    name: Option<String>,
) -> Result<BootstrapState, String> {
    state.lock().await.create_workspace(name.as_deref())
}

#[tauri::command]
pub async fn switch_workspace(
    state: State<'_, SharedState>,
    workspace_id: String,
) -> Result<BootstrapState, String> {
    state.lock().await.switch_workspace(&workspace_id)
}

#[tauri::command]
pub async fn rename_workspace(
    state: State<'_, SharedState>,
    workspace_id: String,
    name: String,
) -> Result<Vec<TerminalWorkspaceDef>, String> {
    state.lock().await.rename_workspace(&workspace_id, &name)
}

#[tauri::command]
pub async fn delete_workspace(
    state: State<'_, SharedState>,
    workspace_id: String,
) -> Result<BootstrapState, String> {
    state.lock().await.delete_workspace(&workspace_id)
}

#[tauri::command]
pub async fn execute_command(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
    capture_trace: Option<bool>,
) -> Result<ExecuteResponse, String> {
    state
        .lock()
        .await
        .execute_command(&tab_id, &command, capture_trace.unwrap_or(false))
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
pub async fn vfs_move(
    state: State<'_, SharedState>,
    tab_id: String,
    src_path: String,
    dst_path: String,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_move(&tab_id, &src_path, &dst_path)
}

#[tauri::command]
pub async fn vfs_copy(
    state: State<'_, SharedState>,
    tab_id: String,
    src_path: String,
    dst_path: String,
    recursive: bool,
) -> Result<VfsMutationResult, String> {
    state
        .lock()
        .await
        .vfs_copy(&tab_id, &src_path, &dst_path, recursive)
}

#[tauri::command]
pub async fn vfs_chmod(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    mode_spec: String,
    recursive: bool,
) -> Result<VfsMutationResult, String> {
    state
        .lock()
        .await
        .vfs_chmod(&tab_id, &path, &mode_spec, recursive)
}

#[tauri::command]
pub async fn vfs_chown(
    state: State<'_, SharedState>,
    tab_id: String,
    path: String,
    owner: Option<String>,
    group: Option<String>,
    recursive: bool,
) -> Result<VfsMutationResult, String> {
    state.lock().await.vfs_chown(
        &tab_id,
        &path,
        owner.as_deref(),
        group.as_deref(),
        recursive,
    )
}

#[tauri::command]
pub async fn vfs_create_symlink(
    state: State<'_, SharedState>,
    tab_id: String,
    target: String,
    link_path: String,
) -> Result<VfsMutationResult, String> {
    state
        .lock()
        .await
        .vfs_create_symlink(&tab_id, &target, &link_path)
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
pub async fn list_troubleshooting_scenarios(
    state: State<'_, SharedState>,
) -> Result<Vec<nexshell_academy::TroubleshootingScenarioCard>, String> {
    state.lock().await.list_troubleshooting_scenarios()
}

#[tauri::command]
pub async fn start_troubleshooting_scenario(
    state: State<'_, SharedState>,
    tab_id: String,
    scenario_id: String,
) -> Result<ActiveLab, String> {
    state
        .lock()
        .await
        .start_troubleshooting_scenario(&tab_id, &scenario_id)
}

#[tauri::command]
pub async fn reset_troubleshooting_scenario(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<ActiveLab, String> {
    state.lock().await.reset_troubleshooting_scenario(&tab_id)
}

#[tauri::command]
pub async fn exit_troubleshooting_scenario(
    state: State<'_, SharedState>,
    tab_id: String,
    restore_snapshot: bool,
) -> Result<Option<BootstrapState>, String> {
    state
        .lock()
        .await
        .exit_troubleshooting_scenario(&tab_id, restore_snapshot)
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
pub async fn get_due_review(
    state: State<'_, SharedState>,
    current_lesson_id: Option<String>,
    force_practice: Option<bool>,
) -> Result<Option<ActiveReviewPrompt>, String> {
    state.lock().await.get_due_review(
        current_lesson_id.as_deref(),
        force_practice.unwrap_or(false),
    )
}

#[tauri::command]
pub async fn submit_review_answer(
    state: State<'_, SharedState>,
    question_id: String,
    selected_index: usize,
    hesitant: Option<bool>,
) -> Result<ReviewSubmissionResult, String> {
    state
        .lock()
        .await
        .submit_review_answer(&question_id, selected_index, hesitant.unwrap_or(false))
}

#[tauri::command]
pub async fn verify_review_mini_task(
    state: State<'_, SharedState>,
    question_id: String,
    command: String,
    hesitant: Option<bool>,
    record_failure: Option<bool>,
) -> Result<ReviewMiniTaskResult, String> {
    state.lock().await.verify_review_mini_task(
        &question_id,
        &command,
        hesitant.unwrap_or(false),
        record_failure.unwrap_or(false),
    )
}

#[tauri::command]
pub async fn postpone_review(
    state: State<'_, SharedState>,
    concept_id: String,
    current_lesson_id: Option<String>,
) -> Result<RetentionDashboard, String> {
    Ok(state
        .lock()
        .await
        .postpone_review(&concept_id, current_lesson_id.as_deref()))
}

#[tauri::command]
pub async fn get_retention_dashboard(
    state: State<'_, SharedState>,
) -> Result<RetentionDashboard, String> {
    Ok(state.lock().await.get_retention_dashboard())
}

#[tauri::command]
pub async fn get_adaptive_profile(
    state: State<'_, SharedState>,
) -> Result<nexshell_academy::AdaptiveProfile, String> {
    Ok(state.lock().await.get_adaptive_profile())
}

#[tauri::command]
pub async fn get_skill_tree(
    state: State<'_, SharedState>,
) -> Result<nexshell_academy::SkillTreeSnapshot, String> {
    Ok(state.lock().await.get_skill_tree())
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
pub async fn list_snapshots(state: State<'_, SharedState>) -> Result<Vec<SnapshotMeta>, String> {
    Ok(state.lock().await.list_snapshots())
}

#[tauri::command]
pub async fn create_snapshot(
    state: State<'_, SharedState>,
    tab_id: String,
    name: String,
    description: String,
) -> Result<SnapshotMeta, String> {
    state
        .lock()
        .await
        .create_snapshot(&tab_id, &name, &description, false, None)
}

#[tauri::command]
pub async fn restore_snapshot(
    state: State<'_, SharedState>,
    tab_id: String,
    snapshot_id: String,
) -> Result<BootstrapState, String> {
    state.lock().await.restore_snapshot(&tab_id, &snapshot_id)
}

#[tauri::command]
pub async fn delete_snapshot(
    state: State<'_, SharedState>,
    snapshot_id: String,
) -> Result<Vec<SnapshotMeta>, String> {
    state.lock().await.delete_snapshot(&snapshot_id)
}

#[tauri::command]
pub async fn save_custom_challenge(
    state: State<'_, SharedState>,
    challenge: ChallengeScenario,
) -> Result<Vec<ChallengeScenario>, String> {
    state.lock().await.save_custom_challenge(challenge)
}

#[tauri::command]
pub async fn delete_custom_challenge(
    state: State<'_, SharedState>,
    challenge_id: String,
) -> Result<Vec<ChallengeScenario>, String> {
    state.lock().await.delete_custom_challenge(&challenge_id)
}

#[tauri::command]
pub async fn export_custom_challenge(
    state: State<'_, SharedState>,
    challenge_id: String,
) -> Result<String, String> {
    state.lock().await.export_custom_challenge(&challenge_id)
}

#[tauri::command]
pub async fn import_custom_challenge(
    state: State<'_, SharedState>,
    raw_json: String,
) -> Result<ChallengeScenario, String> {
    state.lock().await.import_custom_challenge(&raw_json)
}

#[tauri::command]
pub async fn list_plugins(state: State<'_, SharedState>) -> Result<Vec<InstalledPlugin>, String> {
    Ok(state.lock().await.list_plugins())
}

#[tauri::command]
pub async fn install_plugin(
    state: State<'_, SharedState>,
    raw_json: String,
) -> Result<Vec<InstalledPlugin>, String> {
    state.lock().await.install_plugin(&raw_json)
}

#[tauri::command]
pub async fn toggle_plugin(
    state: State<'_, SharedState>,
    plugin_id: String,
    enabled: bool,
) -> Result<Vec<InstalledPlugin>, String> {
    state.lock().await.toggle_plugin(&plugin_id, enabled)
}

#[tauri::command]
pub async fn uninstall_plugin(
    state: State<'_, SharedState>,
    plugin_id: String,
) -> Result<Vec<InstalledPlugin>, String> {
    state.lock().await.uninstall_plugin(&plugin_id)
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

#[tauri::command]
pub async fn get_system_monitor(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::SystemMonitorSnapshot, String> {
    state.lock().await.get_system_monitor(&tab_id)
}

#[tauri::command]
pub async fn monitor_kill_process(
    state: State<'_, SharedState>,
    tab_id: String,
    pid: u32,
    signal: String,
) -> Result<crate::state::SystemMonitorSnapshot, String> {
    state
        .lock()
        .await
        .monitor_kill_process(&tab_id, pid, &signal)
}

#[tauri::command]
pub async fn monitor_renice_process(
    state: State<'_, SharedState>,
    tab_id: String,
    pid: u32,
    nice: i8,
) -> Result<crate::state::SystemMonitorSnapshot, String> {
    state
        .lock()
        .await
        .monitor_renice_process(&tab_id, pid, nice)
}

#[tauri::command]
pub async fn monitor_spawn_workload(
    state: State<'_, SharedState>,
    tab_id: String,
    kind: String,
) -> Result<crate::state::SystemMonitorSnapshot, String> {
    state.lock().await.monitor_spawn_workload(&tab_id, &kind)
}

#[tauri::command]
pub async fn get_software_catalog(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::SoftwareCatalogSnapshot, String> {
    state.lock().await.get_software_catalog(&tab_id)
}

#[tauri::command]
pub async fn software_preview_install(
    state: State<'_, SharedState>,
    package: String,
) -> Result<nexshell_distro::InstallPlan, String> {
    state.lock().await.software_preview_install(&package)
}

#[tauri::command]
pub async fn software_install(
    state: State<'_, SharedState>,
    tab_id: String,
    package: String,
) -> Result<crate::state::SoftwareCatalogSnapshot, String> {
    state.lock().await.software_install(&tab_id, &package)
}

#[tauri::command]
pub async fn software_remove(
    state: State<'_, SharedState>,
    tab_id: String,
    package: String,
    force: bool,
) -> Result<crate::state::SoftwareCatalogSnapshot, String> {
    state.lock().await.software_remove(&tab_id, &package, force)
}

#[tauri::command]
pub async fn software_update(
    state: State<'_, SharedState>,
    tab_id: String,
    package: Option<String>,
) -> Result<crate::state::SoftwareCatalogSnapshot, String> {
    state
        .lock()
        .await
        .software_update(&tab_id, package.as_deref())
}

#[tauri::command]
pub async fn get_daily_missions(
    state: State<'_, SharedState>,
) -> Result<nexshell_academy::DailyMissionsSnapshot, String> {
    Ok(state.lock().await.get_daily_missions())
}

#[tauri::command]
pub async fn start_daily_mission(
    state: State<'_, SharedState>,
    tab_id: String,
    mission_id: String,
) -> Result<crate::state::ActiveLab, String> {
    state.lock().await.start_daily_mission(&tab_id, &mission_id)
}

#[tauri::command]
pub async fn set_user_title(
    state: State<'_, SharedState>,
    title: Option<String>,
) -> Result<nexshell_academy::ProgressSummary, String> {
    state.lock().await.set_user_title(title.as_deref())
}

#[tauri::command]
pub async fn get_network_lab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::NetworkLabSnapshot, String> {
    state.lock().await.get_network_lab(&tab_id)
}

#[tauri::command]
pub async fn network_lab_run(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
) -> Result<crate::state::NetworkLabSnapshot, String> {
    state.lock().await.network_lab_run(&tab_id, &command)
}

#[tauri::command]
pub async fn network_lab_preset(
    state: State<'_, SharedState>,
    tab_id: String,
    preset: String,
) -> Result<crate::state::NetworkLabSnapshot, String> {
    state.lock().await.network_lab_preset(&tab_id, &preset)
}

#[tauri::command]
pub async fn list_script_studio_exercises(
    state: State<'_, SharedState>,
) -> Result<Vec<nexshell_academy::ScriptStudioExerciseCard>, String> {
    Ok(state.lock().await.list_script_studio_exercises())
}

#[tauri::command]
pub async fn verify_script_studio_exercise(
    state: State<'_, SharedState>,
    tab_id: String,
    exercise_id: String,
    script: String,
) -> Result<crate::state::ScriptExerciseVerifyResponse, String> {
    state
        .lock()
        .await
        .verify_script_studio_exercise(&tab_id, &exercise_id, &script)
}

#[tauri::command]
pub async fn get_docker_lab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::DockerLabSnapshot, String> {
    state.lock().await.get_docker_lab(&tab_id)
}

#[tauri::command]
pub async fn docker_lab_run(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
) -> Result<crate::state::DockerLabSnapshot, String> {
    state.lock().await.docker_lab_run(&tab_id, &command)
}

#[tauri::command]
pub async fn docker_lab_seed_sample(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::DockerLabSnapshot, String> {
    state.lock().await.docker_lab_seed_sample(&tab_id)
}

#[tauri::command]
pub async fn get_ssh_lab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::SshLabSnapshot, String> {
    state.lock().await.get_ssh_lab(&tab_id)
}

#[tauri::command]
pub async fn ssh_lab_run(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
) -> Result<crate::state::SshLabSnapshot, String> {
    state.lock().await.ssh_lab_run(&tab_id, &command)
}

#[tauri::command]
pub async fn ssh_lab_preset(
    state: State<'_, SharedState>,
    tab_id: String,
    preset: String,
) -> Result<crate::state::SshLabSnapshot, String> {
    state.lock().await.ssh_lab_preset(&tab_id, &preset)
}

#[tauri::command]
pub async fn get_git_lab(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::GitLabSnapshot, String> {
    state.lock().await.get_git_lab(&tab_id)
}

#[tauri::command]
pub async fn git_lab_run(
    state: State<'_, SharedState>,
    tab_id: String,
    command: String,
) -> Result<crate::state::GitLabSnapshot, String> {
    state.lock().await.git_lab_run(&tab_id, &command)
}

#[tauri::command]
pub async fn git_lab_setup_scenario(
    state: State<'_, SharedState>,
    tab_id: String,
    scenario: String,
) -> Result<crate::state::GitLabSnapshot, String> {
    state
        .lock()
        .await
        .git_lab_setup_scenario(&tab_id, &scenario)
}

#[tauri::command]
pub async fn git_lab_create_pr(
    state: State<'_, SharedState>,
    tab_id: String,
    repo_path: String,
    title: String,
    source_branch: String,
    target_branch: String,
) -> Result<crate::state::GitLabSnapshot, String> {
    state.lock().await.git_lab_create_pr(
        &tab_id,
        &repo_path,
        &title,
        &source_branch,
        &target_branch,
    )
}

#[tauri::command]
pub async fn git_lab_merge_pr(
    state: State<'_, SharedState>,
    tab_id: String,
    repo_path: String,
    pr_id: u32,
) -> Result<crate::state::GitLabSnapshot, String> {
    state
        .lock()
        .await
        .git_lab_merge_pr(&tab_id, &repo_path, pr_id)
}

#[tauri::command]
pub async fn get_kernel_explorer(
    state: State<'_, SharedState>,
    tab_id: String,
) -> Result<crate::state::KernelExplorerSnapshot, String> {
    state.lock().await.get_kernel_explorer(&tab_id)
}

#[tauri::command]
pub async fn list_incidents(
    state: State<'_, SharedState>,
) -> Result<Vec<nexshell_academy::IncidentScenarioCard>, String> {
    Ok(state.lock().await.list_incidents())
}

#[tauri::command]
pub async fn start_incident(
    state: State<'_, SharedState>,
    tab_id: String,
    incident_id: String,
) -> Result<ActiveLab, String> {
    state.lock().await.start_incident(&tab_id, &incident_id)
}

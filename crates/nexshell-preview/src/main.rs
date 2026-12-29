#[path = "../../../src-tauri/src/state.rs"]
mod state;

use std::path::PathBuf;

use nexshell_distro::DistroId;
use serde_json::{json, Value};
use state::{AppSettings, AppState};
use tiny_http::{Header, Method, Response, Server};

/// Dev-only HTTP bridge on 127.0.0.1:4175 exposing the EXACT `AppState` commands
/// so the React UI runs against the real Rust simulation engine in browser verification.
#[tokio::main]
async fn main() {
    let port = std::env::var("NEXSHELL_PREVIEW_PORT").unwrap_or_else(|_| "4175".into());
    let addr = format!("127.0.0.1:{}", port);
    let server = Server::http(&addr).expect("bind preview bridge");

    let data_dir = std::env::var("NEXSHELL_PREVIEW_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(".nexshell-dev-data"));
    let resources_dir = PathBuf::from("content");
    let mut app = AppState::initialize(data_dir, Some(resources_dir));
    if let Ok(install_dir) = std::env::var("NEXSHELL_PREVIEW_INSTALL_DIR") {
        if !install_dir.trim().is_empty() {
            app.install_dir = PathBuf::from(install_dir);
        }
    }
    if let (Ok(base_url), Ok(pubkey)) = (
        std::env::var("NEXSHELL_PREVIEW_UPDATE_BASE_URL"),
        std::env::var("NEXSHELL_PREVIEW_UPDATE_PUBKEY"),
    ) {
        if !base_url.trim().is_empty() && !pubkey.trim().is_empty() {
            app.updater_config = nexshell_updater::UpdaterConfig::for_testing(
                &base_url,
                "Aswany-dev/NexShell",
                Some(pubkey),
                false,
            );
        }
    }

    println!("NexShell preview bridge listening on http://{}", addr);

    for mut req in server.incoming_requests() {
        let cors_origin =
            Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();
        let cors_headers =
            Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]).unwrap();
        let cors_methods = Header::from_bytes(
            &b"Access-Control-Allow-Methods"[..],
            &b"POST, GET, OPTIONS"[..],
        )
        .unwrap();

        if req.method() == &Method::Options {
            let resp = Response::empty(204)
                .with_header(cors_origin)
                .with_header(cors_headers)
                .with_header(cors_methods);
            let _ = req.respond(resp);
            continue;
        }

        let cmd = req
            .url()
            .trim_start_matches("/api/")
            .trim_start_matches('/')
            .to_string();
        let mut body_str = String::new();
        let _ = req.as_reader().read_to_string(&mut body_str);
        let args: Value = if body_str.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&body_str).unwrap_or_else(|_| json!({}))
        };

        let result: Result<Value, String> = match cmd.as_str() {
            "get_bootstrap_state" => app
                .get_bootstrap_state()
                .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
            "create_tab" => {
                let d = app.settings.active_distro;
                serde_json::to_value(app.create_tab_internal(d)).map_err(|e| e.to_string())
            }
            "close_tab" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.close_tab(id)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "rename_tab" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let title = args.get("title").and_then(Value::as_str).unwrap_or("");
                app.rename_tab(id, title)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "duplicate_tab" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.duplicate_tab(id)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "save_workspace_layout" => {
                let parsed: Result<state::WorkspaceLayout, _> = args
                    .get("layout")
                    .cloned()
                    .ok_or_else(|| "missing layout".into())
                    .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
                parsed
                    .map(|l| app.save_workspace_layout(l))
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "create_workspace" => {
                let name = args.get("name").and_then(Value::as_str);
                app.create_workspace(name)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "switch_workspace" => {
                let wid = args
                    .get("workspaceId")
                    .and_then(Value::as_str)
                    .unwrap_or("ws-1");
                app.switch_workspace(wid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "rename_workspace" => {
                let wid = args
                    .get("workspaceId")
                    .and_then(Value::as_str)
                    .unwrap_or("ws-1");
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                app.rename_workspace(wid, name)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "delete_workspace" => {
                let wid = args
                    .get("workspaceId")
                    .and_then(Value::as_str)
                    .unwrap_or("ws-1");
                app.delete_workspace(wid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "execute_command" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let c = args.get("command").and_then(Value::as_str).unwrap_or("");
                let capture_trace = args
                    .get("captureTrace")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.execute_command(id, c, capture_trace)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "analyze_input" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let line = args.get("line").and_then(Value::as_str).unwrap_or("");
                let cursor = args.get("cursor").and_then(Value::as_u64).unwrap_or(0) as usize;
                serde_json::to_value(app.analyze(id, line, cursor)).map_err(|e| e.to_string())
            }
            "get_command_hover" => {
                let c = args.get("command").and_then(Value::as_str).unwrap_or("");
                serde_json::to_value(app.get_command_hover(c)).map_err(|e| e.to_string())
            }
            "list_commands" => serde_json::to_value(app.list_commands()).map_err(|e| e.to_string()),
            "switch_distro" => {
                let d = args
                    .get("distro")
                    .and_then(Value::as_str)
                    .unwrap_or("ubuntu");
                let id = DistroId::parse(d).ok_or_else(|| format!("Unknown distro: {}", d));
                id.and_then(|did| app.switch_distro(did))
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "reset_vfs" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.reset_vfs(id)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_list_dir" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("/");
                let show_hidden = args
                    .get("showHidden")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_list_dir(id, path, show_hidden)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_stat" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("/");
                app.vfs_stat(id, path)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_read_preview" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("/");
                app.vfs_read_preview(id, path)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_create_file" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                app.vfs_create_file(id, path, content)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_write_file" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                app.vfs_write_file(id, path, content)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_mkdir" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                app.vfs_mkdir(id, path)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_rename" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let old_path = args.get("oldPath").and_then(Value::as_str).unwrap_or("");
                let new_path = args.get("newPath").and_then(Value::as_str).unwrap_or("");
                app.vfs_rename(id, old_path, new_path)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_delete" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let recursive = args
                    .get("recursive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_delete(id, path, recursive)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_search" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let root_path = args.get("rootPath").and_then(Value::as_str).unwrap_or("/");
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let show_hidden = args
                    .get("showHidden")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_search(id, root_path, query, show_hidden)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_move" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let src = args.get("srcPath").and_then(Value::as_str).unwrap_or("");
                let dst = args.get("dstPath").and_then(Value::as_str).unwrap_or("");
                app.vfs_move(id, src, dst)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_copy" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let src = args.get("srcPath").and_then(Value::as_str).unwrap_or("");
                let dst = args.get("dstPath").and_then(Value::as_str).unwrap_or("");
                let recursive = args
                    .get("recursive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_copy(id, src, dst, recursive)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_chmod" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let mode_spec = args.get("modeSpec").and_then(Value::as_str).unwrap_or("");
                let recursive = args
                    .get("recursive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_chmod(id, path, mode_spec, recursive)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_chown" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let owner = args.get("owner").and_then(Value::as_str);
                let group = args.get("group").and_then(Value::as_str);
                let recursive = args
                    .get("recursive")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.vfs_chown(id, path, owner, group, recursive)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "vfs_create_symlink" => {
                let id = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let target = args.get("target").and_then(Value::as_str).unwrap_or("");
                let link_path = args.get("linkPath").and_then(Value::as_str).unwrap_or("");
                app.vfs_create_symlink(id, target, link_path)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_lesson_detail" => {
                let lid = args
                    .get("lessonId")
                    .and_then(Value::as_str)
                    .unwrap_or("l1-intro");
                app.get_lesson_detail(lid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "start_lesson_exercise" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let lid = args
                    .get("lessonId")
                    .and_then(Value::as_str)
                    .unwrap_or("l1-intro");
                let idx = args
                    .get("exerciseIndex")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize;
                app.start_lab(tid, lid, Some(idx))
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "start_lesson_challenge" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let lid = args
                    .get("lessonId")
                    .and_then(Value::as_str)
                    .unwrap_or("l1-intro");
                app.start_lab(tid, lid, None)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "start_scenario" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let sid = args.get("scenarioId").and_then(Value::as_str).unwrap_or("");
                app.start_scenario(tid, sid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_troubleshooting_scenarios" => app
                .list_troubleshooting_scenarios()
                .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
            "start_troubleshooting_scenario" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let sid = args.get("scenarioId").and_then(Value::as_str).unwrap_or("");
                app.start_troubleshooting_scenario(tid, sid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "reset_troubleshooting_scenario" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.reset_troubleshooting_scenario(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "exit_troubleshooting_scenario" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let restore = args
                    .get("restoreSnapshot")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.exit_troubleshooting_scenario(tid, restore)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "record_lab_hint" => app
                .record_lab_hint()
                .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
            "clear_active_lab" => {
                app.clear_active_lab();
                Ok(json!(null))
            }
            "submit_assessment" => {
                let lid = args
                    .get("lessonId")
                    .and_then(Value::as_str)
                    .unwrap_or("l1-intro");
                let ans: Vec<usize> = args
                    .get("answers")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                app.submit_assessment(lid, &ans)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_due_review" => {
                let lid = args.get("currentLessonId").and_then(Value::as_str);
                let force = args
                    .get("forcePractice")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.get_due_review(lid, force)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "submit_review_answer" => {
                let qid = args.get("questionId").and_then(Value::as_str).unwrap_or("");
                let idx = args
                    .get("selectedIndex")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize;
                let hesitant = args
                    .get("hesitant")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.submit_review_answer(qid, idx, hesitant)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "verify_review_mini_task" => {
                let qid = args.get("questionId").and_then(Value::as_str).unwrap_or("");
                let cmd_str = args.get("command").and_then(Value::as_str).unwrap_or("");
                let hesitant = args
                    .get("hesitant")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let record_failure = args
                    .get("recordFailure")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.verify_review_mini_task(qid, cmd_str, hesitant, record_failure)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "postpone_review" => {
                let cid = args.get("conceptId").and_then(Value::as_str).unwrap_or("");
                let lid = args.get("currentLessonId").and_then(Value::as_str);
                serde_json::to_value(app.postpone_review(cid, lid)).map_err(|e| e.to_string())
            }
            "get_retention_dashboard" => {
                serde_json::to_value(app.get_retention_dashboard()).map_err(|e| e.to_string())
            }
            "get_adaptive_profile" => {
                serde_json::to_value(app.get_adaptive_profile()).map_err(|e| e.to_string())
            }
            "get_skill_tree" => {
                serde_json::to_value(app.get_skill_tree()).map_err(|e| e.to_string())
            }
            "get_progress_report" => {
                serde_json::to_value(app.progress_report()).map_err(|e| e.to_string())
            }
            "export_progress" => app.export_progress_json().map(|s| json!(s)),
            "import_progress" => {
                let raw = args.get("rawJson").and_then(Value::as_str).unwrap_or("");
                app.import_progress_json(raw)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_playground_scripts" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.list_playground_scripts(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "save_playground_script" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let path = args.get("path").and_then(Value::as_str).unwrap_or("");
                let content = args.get("content").and_then(Value::as_str).unwrap_or("");
                app.save_playground_script(tid, path, content)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "run_playground_script" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let script = args.get("script").and_then(Value::as_str).unwrap_or("");
                let script_args: Vec<String> = args
                    .get("args")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let trace = args.get("trace").and_then(Value::as_bool).unwrap_or(false);
                app.run_playground_script(tid, script, script_args, trace)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_snapshots" => {
                serde_json::to_value(app.list_snapshots()).map_err(|e| e.to_string())
            }
            "create_snapshot" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let name = args.get("name").and_then(Value::as_str).unwrap_or("");
                let desc = args
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                app.create_snapshot(tid, name, desc, false, None)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "restore_snapshot" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let sid = args.get("snapshotId").and_then(Value::as_str).unwrap_or("");
                app.restore_snapshot(tid, sid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "delete_snapshot" => {
                let sid = args.get("snapshotId").and_then(Value::as_str).unwrap_or("");
                app.delete_snapshot(sid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "save_custom_challenge" => {
                let parsed: Result<nexshell_academy::ChallengeScenario, _> = args
                    .get("challenge")
                    .cloned()
                    .ok_or_else(|| "missing challenge".into())
                    .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
                parsed
                    .and_then(|c| app.save_custom_challenge(c))
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "delete_custom_challenge" => {
                let cid = args
                    .get("challengeId")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                app.delete_custom_challenge(cid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "export_custom_challenge" => {
                let cid = args
                    .get("challengeId")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                app.export_custom_challenge(cid).map(|s| json!(s))
            }
            "import_custom_challenge" => {
                let raw = args.get("rawJson").and_then(Value::as_str).unwrap_or("");
                app.import_custom_challenge(raw)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_plugins" => serde_json::to_value(app.list_plugins()).map_err(|e| e.to_string()),
            "install_plugin" => {
                let raw = args.get("rawJson").and_then(Value::as_str).unwrap_or("");
                app.install_plugin(raw)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "toggle_plugin" => {
                let pid = args.get("pluginId").and_then(Value::as_str).unwrap_or("");
                let enabled = args
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                app.toggle_plugin(pid, enabled)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "uninstall_plugin" => {
                let pid = args.get("pluginId").and_then(Value::as_str).unwrap_or("");
                app.uninstall_plugin(pid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "update_settings" => {
                let parsed: Result<AppSettings, _> = args
                    .get("settings")
                    .cloned()
                    .ok_or_else(|| "missing settings".into())
                    .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()));
                parsed
                    .map(|s| app.update_settings(s))
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "check_for_updates" => {
                let res = app.check_for_updates().await;
                serde_json::to_value(res).map_err(|e| e.to_string())
            }
            "apply_available_update" => app
                .apply_available_update()
                .await
                .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string())),
            "set_immersive_fullscreen" => {
                let enabled = args
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                Ok(json!({
                    "is_fullscreen": enabled,
                    "immersive_active": enabled,
                    "fallback_borderless": false,
                    "supported": true,
                    "message": null
                }))
            }
            "get_window_fullscreen_state" => {
                let enabled = app.settings.immersive_mode;
                Ok(json!({
                    "is_fullscreen": enabled,
                    "immersive_active": enabled,
                    "fallback_borderless": false,
                    "supported": true,
                    "message": null
                }))
            }
            "get_system_monitor" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_system_monitor(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "monitor_kill_process" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let pid = args.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                let signal = args
                    .get("signal")
                    .and_then(Value::as_str)
                    .unwrap_or("SIGTERM");
                app.monitor_kill_process(tid, pid, signal)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "monitor_renice_process" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let pid = args.get("pid").and_then(Value::as_u64).unwrap_or(0) as u32;
                let nice = args.get("nice").and_then(Value::as_i64).unwrap_or(0) as i8;
                app.monitor_renice_process(tid, pid, nice)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "monitor_spawn_workload" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let kind = args.get("kind").and_then(Value::as_str).unwrap_or("cpu");
                app.monitor_spawn_workload(tid, kind)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_software_catalog" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_software_catalog(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "software_preview_install" => {
                let pkg = args.get("package").and_then(Value::as_str).unwrap_or("");
                app.software_preview_install(pkg)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "software_install" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let pkg = args.get("package").and_then(Value::as_str).unwrap_or("");
                app.software_install(tid, pkg)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "software_remove" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let pkg = args.get("package").and_then(Value::as_str).unwrap_or("");
                let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
                app.software_remove(tid, pkg, force)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "software_update" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let pkg = args.get("package").and_then(Value::as_str);
                app.software_update(tid, pkg)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_daily_missions" => {
                serde_json::to_value(app.get_daily_missions()).map_err(|e| e.to_string())
            }
            "start_daily_mission" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let mid = args.get("missionId").and_then(Value::as_str).unwrap_or("");
                app.start_daily_mission(tid, mid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "set_user_title" => {
                let title = args.get("title").and_then(Value::as_str);
                app.set_user_title(title)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_network_lab" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_network_lab(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "network_lab_run" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let cmd_str = args.get("command").and_then(Value::as_str).unwrap_or("");
                app.network_lab_run(tid, cmd_str)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "network_lab_preset" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let preset = args
                    .get("preset")
                    .and_then(Value::as_str)
                    .unwrap_or("reset");
                app.network_lab_preset(tid, preset)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_script_studio_exercises" => {
                serde_json::to_value(app.list_script_studio_exercises()).map_err(|e| e.to_string())
            }
            "verify_script_studio_exercise" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let eid = args.get("exerciseId").and_then(Value::as_str).unwrap_or("");
                let script = args.get("script").and_then(Value::as_str).unwrap_or("");
                app.verify_script_studio_exercise(tid, eid, script)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_docker_lab" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_docker_lab(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "docker_lab_run" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let cmd_str = args.get("command").and_then(Value::as_str).unwrap_or("");
                app.docker_lab_run(tid, cmd_str)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "docker_lab_seed_sample" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.docker_lab_seed_sample(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_ssh_lab" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_ssh_lab(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "ssh_lab_run" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let cmd_str = args.get("command").and_then(Value::as_str).unwrap_or("");
                app.ssh_lab_run(tid, cmd_str)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "ssh_lab_preset" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let preset = args
                    .get("preset")
                    .and_then(Value::as_str)
                    .unwrap_or("reset");
                app.ssh_lab_preset(tid, preset)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_git_lab" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_git_lab(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "git_lab_run" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let cmd_str = args.get("command").and_then(Value::as_str).unwrap_or("");
                app.git_lab_run(tid, cmd_str)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "git_lab_setup_scenario" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let sc = args
                    .get("scenario")
                    .and_then(Value::as_str)
                    .unwrap_or("feature_branch");
                app.git_lab_setup_scenario(tid, sc)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "git_lab_create_pr" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let repo = args.get("repoPath").and_then(Value::as_str).unwrap_or("");
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Update");
                let src = args
                    .get("sourceBranch")
                    .and_then(Value::as_str)
                    .unwrap_or("feature");
                let tgt = args
                    .get("targetBranch")
                    .and_then(Value::as_str)
                    .unwrap_or("main");
                app.git_lab_create_pr(tid, repo, title, src, tgt)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "git_lab_merge_pr" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let repo = args.get("repoPath").and_then(Value::as_str).unwrap_or("");
                let pr_id = args.get("prId").and_then(Value::as_u64).unwrap_or(1) as u32;
                app.git_lab_merge_pr(tid, repo, pr_id)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "get_kernel_explorer" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                app.get_kernel_explorer(tid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            "list_incidents" => {
                serde_json::to_value(app.list_incidents()).map_err(|e| e.to_string())
            }
            "start_incident" => {
                let tid = args.get("tabId").and_then(Value::as_str).unwrap_or("tab-1");
                let iid = args.get("incidentId").and_then(Value::as_str).unwrap_or("");
                app.start_incident(tid, iid)
                    .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
            }
            other => Err(format!("Unknown preview command: {}", other)),
        };

        let content_type =
            Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
        let (status, body) = match result {
            Ok(val) => (200, serde_json::to_string(&val).unwrap()),
            Err(e) => (400, serde_json::to_string(&json!({ "error": e })).unwrap()),
        };
        let resp = Response::from_string(body)
            .with_status_code(status)
            .with_header(content_type)
            .with_header(cors_origin)
            .with_header(cors_headers)
            .with_header(cors_methods);
        let _ = req.respond(resp);
    }
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod commands;
mod voice;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use flow_app::{data_dir, run_scheduled, Chat, ModelList, Planner, RunStatus, Runs};
use tauri::Manager;

use crate::commands::App;

/// `schedule run <id> --data <dir>`: how the system's scheduler starts the app
/// to run a flow, with no window.
fn scheduled_run() -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let (id, data) = match words.as_slice() {
        ["schedule", "run", id] => (*id, data_dir()),
        ["schedule", "run", id, "--data", data] => (*id, PathBuf::from(data)),
        _ => return None,
    };
    let Ok(runtime) = tokio::runtime::Runtime::new() else {
        return Some(ExitCode::FAILURE);
    };
    let program = std::env::current_exe().ok();
    let record = runtime.block_on(run_scheduled(&data, id, true, program.as_deref()));
    Some(
        match record.is_ok_and(|record| record.status == RunStatus::Succeeded) {
            true => ExitCode::SUCCESS,
            false => ExitCode::FAILURE,
        },
    )
}

fn main() -> ExitCode {
    if let Some(code) = scheduled_run() {
        return code;
    }
    if let Some(code) = apps::run_tools() {
        return code;
    }
    if let Some(code) = apps::run_box() {
        return code;
    }
    let built = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        // Used from Rust only, so it need not watch the page for links.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .manage(App {
            models: ModelList::default(),
            runs: Runs::default(),
            planner: Planner::default(),
            chat: Chat::default(),
            apps: Default::default(),
            builder: Default::default(),
            presses: Default::default(),
            data: data_dir(),
        })
        .invoke_handler(tauri::generate_handler![
            commands::default_folder,
            voice::voice_typing,
            commands::chat_send,
            commands::chat_answer,
            commands::chat_stop,
            commands::chat_remote_on,
            commands::chat_remote_off,
            commands::flow_from_answer,
            commands::open_claude_link,
            commands::folder_list,
            commands::folder_read,
            commands::folder_new,
            commands::folder_reveal,
            commands::settings_get,
            commands::settings_save,
            commands::claude_check,
            commands::reading_models,
            commands::find_step_skills,
            commands::saver_ready,
            commands::saver_prepare,
            commands::saver_remove,
            commands::examples,
            commands::recovery_load,
            commands::recovery_save,
            commands::recovery_clear,
            commands::open_flow,
            commands::parse_flow,
            commands::flow_markdown,
            commands::save_flow,
            commands::favorites_list,
            commands::favorite_add,
            commands::favorite_open,
            commands::favorite_remove,
            commands::apps_list,
            commands::app_sites,
            commands::flow_apps,
            commands::app_allow,
            commands::app_changes,
            commands::app_undo,
            commands::app_open,
            commands::app_button_choose,
            commands::app_button_plan,
            commands::app_button_run,
            commands::app_button_decline,
            commands::app_delete,
            commands::app_build,
            commands::app_build_stop,
            commands::app_go_back,
            commands::app_share,
            commands::app_receive,
            commands::app_receive_accept,
            commands::app_receive_discard,
            commands::check_flow,
            commands::describe_flow,
            commands::start_run,
            commands::answer_checkpoint,
            commands::stop_run,
            commands::history_list,
            commands::history_load,
            commands::history_clear,
            commands::history_delete,
            commands::history_edit,
            commands::save_answer,
            commands::open_data_folder,
            commands::schedule_list,
            commands::schedule_add,
            commands::schedule_remove,
            commands::github_token_state,
            commands::save_github_token,
            commands::github_account,
            commands::github_publish,
            commands::open_token_page,
            commands::open_github_link,
            commands::search_skills,
            commands::repo_skills,
            commands::review_skills,
            commands::install_skills,
            commands::installed_skills,
            commands::remove_skill,
            commands::skill_choices,
            commands::create_propose,
            commands::create_cancel,
            commands::create_approve,
            commands::connector_read,
            commands::connectors_of_claude,
            commands::connector_keep,
            commands::connector_test,
            commands::connector_status,
        ])
        .build(tauri::generate_context!());
    let app = match built {
        Ok(app) => app,
        Err(e) => {
            eprintln!("the window could not be opened: {e}");
            return ExitCode::FAILURE;
        }
    };
    app.run(|handle, event| {
        // Calls to Claude would outlive the window and go on spending.
        if !matches!(event, tauri::RunEvent::Exit) {
            return;
        }
        let state = handle.state::<App>();
        let runs = state.runs.stop_all();
        let building = state.builder.stop();
        // And one kept for Remote Control could still be reached.
        state.chat.close();
        if runs > 0 || building {
            std::thread::sleep(Duration::from_millis(500));
        }
        for _ in 0..40 {
            if !state.chat.is_open() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    ExitCode::SUCCESS
}

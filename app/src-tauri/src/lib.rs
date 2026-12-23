mod account;
mod attach;
mod chat;
mod chats;
mod files;
mod handoff;
mod history;
mod live;
mod providers;
mod pty;
mod store;
mod team;

use tauri_plugin_dialog::DialogExt;

/// The user's home folder (Claude Code never saves trust for it, see the trust auto-answer).
#[tauri::command]
fn home_dir() -> Option<String> {
    dirs::home_dir().map(|p| p.to_string_lossy().into_owned())
}

/// Who is waiting for an answer / working right now, for tools outside ORCA (scripts, watchers):
/// `<cache>/orca/status.json`, rewritten by the UI when it changes.
#[tauri::command]
fn write_status(json: String) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(&json).map_err(|e| e.to_string())?;
    let dir = dirs::cache_dir().ok_or("no cache folder")?.join("orca");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("status.json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join("status.json")).map_err(|e| e.to_string())
}

/// Native folder picker (runs off the main thread because the command is async).
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    app.dialog()
        .file()
        .blocking_pick_folder()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(pty::Ptys::default())
        .manage(chat::Chats::default())
        .manage(history::Cache::default())
        .invoke_handler(tauri::generate_handler![
            pick_folder,
            write_status,
            home_dir,
            attach::clipboard_image,
            attach::clipboard_paste,
            attach::save_attachment,
            attach::pick_files,
            chat::chat_start,
            chat::chat_send,
            chat::chat_kill,
            chat::chat_history,
            chat::read_image,
            files::file_info,
            files::read_file,
            files::open_external,
            files::clipboard_copy,
            files::list_files,
            pty::pty_spawn,
            account::auth_status,
            account::auth_login,
            account::auth_logout,
            account::claude_info,
            account::claude_latest,
            account::claude_update,
            providers::providers_list,
            providers::provider_save,
            providers::provider_delete,
            providers::provider_probe,
            providers::providers_detect,
            pty::pty_write,
            pty::pty_resize,
            pty::pty_kill,
            history::list_history,
            chats::chat_preview,
            chats::search_chats,
            chats::delete_chat,
            chats::rename_chat,
            store::get_notes,
            store::set_notes,
            store::get_archived,
            store::set_archived,
            store::set_budget_aware,
            store::rename_project,
            store::set_project_accent,
            store::get_settings,
            store::set_settings,
            live::list_live,
            store::list_projects,
            store::add_project,
            store::remove_project,
            store::add_node,
            store::rename_node,
            store::delete_node,
            store::link_session,
            store::unlink_session,
            store::get_graph,
            store::save_graph,
            store::get_role,
            store::set_role,
            store::set_budget,
            store::set_budget_override,
            store::set_agents,
            store::set_node_model,
            store::set_team,
            store::set_members,
            store::set_lead_model,
            team::list_teams,
            team::read_team,
            team::append_team,
            team::mark_team_read,
            team::team_path,
            team::conversation,
            handoff::list_handoffs,
            handoff::read_handoff,
            handoff::append_handoff,
            handoff::mark_delivered,
            handoff::handoff_path,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ORCA");
}

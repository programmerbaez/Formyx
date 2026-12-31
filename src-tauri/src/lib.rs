pub mod analysis_providers;
pub mod architecture;
mod commands;
pub mod database;
pub mod domain;
pub mod errors;
pub mod github;
pub mod guests;
pub mod mcp;
pub mod paging;
pub mod product;
pub mod repositories;
pub mod services;
mod team_merge;
pub mod team_sync;
pub mod updates;
pub mod wiki;

use tauri::Manager;

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(github::Session::default())
        .setup(|app| {
            let path = database::storage_path(app.path().app_data_dir()?.as_path())?;
            let db = database::Database::deferred(&path);
            app.manage(db);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::database_info,
            mcp::mcp_state,
            mcp::mcp_revision,
            mcp::mcp_set_enabled,
            mcp::mcp_review,
            team_sync::team_configure,
            team_sync::team_invite,
            team_sync::team_invitations,
            team_sync::team_invitation_respond,
            team_sync::team_share_analysis,
            team_sync::team_history,
            team_sync::team_refresh_history,
            team_sync::team_status,
            team_sync::team_toggle,
            team_sync::team_member,
            team_sync::team_open,
            team_sync::team_sync_now,
            team_sync::team_sync_all,
            guests::guests_state,
            guests::guests_sync,
            guests::guests_add,
            guests::guests_remove,
            guests::guests_open,
            commands::snapshot,
            paging::tasks_page_cmd,
            paging::activity_page_cmd,
            paging::metrics_cmd,
            commands::save_entity,
            commands::delete_entity,
            commands::create_project_with_template,
            commands::duplicate_project,
            commands::toggle_project_favorite,
            commands::reorder_columns,
            commands::duplicate_column,
            commands::delete_column_with_transfer,
            commands::move_task_to_column,
            commands::move_task,
            commands::close_cycle,
            commands::save_checklist_item,
            commands::delete_checklist_item,
            commands::link_task_commit,
            commands::unlink_task_commit,
            commands::dismiss_commit_suggestion,
            commands::set_labels,
            commands::save_setting,
            commands::create_backup,
            commands::list_backups,
            commands::restore_backup,
            commands::import_issue,
            commands::export_workspace,
            commands::import_workspace,
            commands::open_data_folder,
            commands::refresh_issue,
            commands::open_repository,
            github::github_connect,
            github::github_oauth_enabled,
            github::github_oauth_open_verification,
            github::github_oauth_start,
            github::github_oauth_poll,
            github::github_oauth_cancel,
            github::github_oauth_restore,
            github::github_disconnect,
            github::github_repos,
            github::github_repos_page,
            github::github_import_repo,
            github::github_link_repo,
            github::github_select_branch,
            github::github_sync_project_repo,
            github::github_sync_project,
            github::github_sync_all,
            github::github_fetch_commit_detail,
            github::github_import_commit_url,
            github::github_sync,
            github::github_cancel_sync,
            github::github_project,
            wiki::wiki_pick_local,
            wiki::wiki_set_source,
            wiki::wiki_get_state,
            wiki::wiki_generate,
            wiki::wiki_cancel,
            architecture::architecture_get,
            architecture::architecture_generate,
            analysis_providers::analysis_providers_list,
            analysis_providers::analysis_provider_get,
            analysis_providers::analysis_provider_set,
            analysis_providers::analysis_provider_clear,
            analysis_providers::analysis_project_provider_override_get,
            analysis_providers::analysis_provider_check,
            analysis_providers::analysis_gitdiagram_query,
            analysis_providers::analysis_external_result_get,
            updates::updates_current,
            updates::updates_check,
            updates::updates_download,
            updates::updates_open_release,
        ])
        .run(tauri::generate_context!())
}
pub mod wiki_parser;

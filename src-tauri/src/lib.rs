pub mod commands;
pub mod database;
pub mod error;
pub mod events;
pub mod models;
pub mod platform;
pub mod scheduler;
pub mod services;
pub mod tray;

use crate::database::Database;
use crate::events::EVENT_PLATFORM_CAPABILITIES;
use crate::services::batch::BatchService;
use crate::services::git_write::locks::RepoWriteLockPool;
use crate::services::git_write::GitWriteEngine;
use crate::services::notification::NotificationService;
use crate::services::pipeline::PipelineService;
use crate::services::repository::RepositoryCoordinator;
use crate::services::safety::SnapshotService;
use crate::services::watcher::WatcherEngine;
use std::sync::Arc;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[cfg(target_os = "macos")]
use tauri::TitleBarStyle;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;

            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("gitpulse.db");
            let db = Database::open(&db_path)?;
            let settings = db.get_app_settings().unwrap_or_default();

            let notifier = Arc::new(NotificationService::new());
            let coordinator = RepositoryCoordinator::new(db.clone(), notifier);
            let watcher = WatcherEngine::new(coordinator.clone());
            let lock_pool = RepoWriteLockPool::new();
            let snapshot_service = SnapshotService::new(db.clone(), lock_pool.clone());
            let git_writer = GitWriteEngine::new(
                db.clone(),
                coordinator.clone(),
                snapshot_service.clone(),
                lock_pool,
            );
            let batch_service = BatchService::new(
                db.clone(),
                coordinator.clone(),
                git_writer.clone(),
                snapshot_service.clone(),
            );
            let pipeline_service = PipelineService::new(
                db.clone(),
                git_writer.clone(),
                snapshot_service.clone(),
            );

            let batch_for_tray = batch_service.clone();
            app.manage(db.clone());
            app.manage(coordinator.clone());
            app.manage(watcher.clone());
            app.manage(snapshot_service);
            app.manage(git_writer);
            app.manage(batch_service);
            app.manage(pipeline_service);

            // Build main window conditionally per OS
            let mut win_builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("GitPulse · 仓脉")
                    .inner_size(1240.0, 820.0)
                    .min_inner_size(960.0, 640.0)
                    .center();

            #[cfg(target_os = "macos")]
            {
                win_builder = win_builder
                    .transparent(true)
                    .title_bar_style(TitleBarStyle::Overlay)
                    .hidden_title(true);
            }

            #[cfg(not(target_os = "macos"))]
            {
                win_builder = win_builder.transparent(false).decorations(true);
            }

            let main_window = win_builder.build()?;

            // Default window size: 75% of the current monitor logical resolution, centered
            if let Ok(Some(monitor)) = main_window
                .current_monitor()
                .or_else(|_| main_window.primary_monitor())
            {
                let scale = monitor.scale_factor().max(1.0);
                let screen_w = monitor.size().width as f64 / scale;
                let screen_h = monitor.size().height as f64 / scale;
                let max_w = (screen_w - 32.0).max(960.0);
                let max_h = (screen_h - 48.0).max(640.0);
                let target_w = (screen_w * 0.75).round().clamp(960.0, max_w);
                let target_h = (screen_h * 0.75).round().clamp(640.0, max_h);
                let _ = main_window.set_size(tauri::LogicalSize::new(target_w, target_h));
                let _ = main_window.center();
            }

            // Apply initial vibrancy & capability state
            let caps = platform::apply_window_vibrancy(&main_window, &settings.vibrancy_mode);
            let _ = app.emit(EVENT_PLATFORM_CAPABILITIES, caps);

            // Build system tray
            tray::build_tray(
                app.handle(),
                &db,
                coordinator.clone(),
                watcher.clone(),
                batch_for_tray,
            )?;

            // Close to tray + focus refresh (recheck Reduce Transparency & trigger light poll with startup cooldown)
            let db_for_events = db.clone();
            let app_for_events = app.handle().clone();
            let coord_for_focus = coordinator.clone();
            let watcher_for_focus = watcher.clone();
            let app_started_at = std::time::Instant::now();
            main_window.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let close_to_tray = db_for_events
                        .get_app_settings()
                        .map(|s| s.close_to_tray)
                        .unwrap_or(true);
                    if close_to_tray {
                        api.prevent_close();
                        if let Some(w) = app_for_events.get_webview_window("main") {
                            let _ = w.hide();
                        }
                    }
                }
                WindowEvent::Focused(true) => {
                    if let Some(w) = app_for_events.get_webview_window("main") {
                        let mode = db_for_events
                            .get_app_settings()
                            .map(|s| s.vibrancy_mode)
                            .unwrap_or_else(|_| "auto".to_string());
                        let caps = platform::apply_window_vibrancy(&w, &mode);
                        let _ = app_for_events.emit(EVENT_PLATFORM_CAPABILITIES, caps);
                    }
                    // Skip heavy focus polling during first 15s of cold startup so UI opens smoothly
                    if app_started_at.elapsed() >= std::time::Duration::from_secs(15) {
                        let c = coord_for_focus.clone();
                        let wt = watcher_for_focus.clone();
                        let h = app_for_events.clone();
                        tauri::async_runtime::spawn(async move {
                            if !wt.is_paused_sync() && c.poll_if_due(Some(&h), 90).await {
                                wt.mark_synced(Some(&h)).await;
                            }
                        });
                    }
                }
                _ => {}
            });

            // Start background scheduler (Tier 3 60s polling + watch initialization)
            scheduler::spawn_background_scheduler(coordinator, watcher, app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::repositories::get_dashboard_summary,
            commands::repositories::list_repositories,
            commands::repositories::get_repository_detail,
            commands::repositories::scan_repositories,
            commands::repositories::refresh_repository,
            commands::repositories::refresh_all_repositories,
            commands::repositories::manual_fetch_repository,
            commands::repositories::toggle_repository_favorite,
            commands::repositories::toggle_repository_pinned,
            commands::repositories::set_repository_group,
            commands::repositories::rename_repository,
            commands::repositories::list_groups,
            commands::repositories::create_group,
            commands::repositories::delete_group,
            commands::repositories::get_pending_overview,
            commands::repositories::prune_missing_repositories,
            commands::repositories::delete_repository,
            commands::commits::list_commits,
            commands::commits::list_git_events,
            commands::commits::get_commit_detail,
            commands::commits::get_commit_file_diff,
            commands::branches::list_branches,
            commands::branches::list_worktrees,
            commands::statistics::get_statistics,
            commands::watcher::get_watcher_status,
            commands::watcher::set_watcher_paused,
            commands::watcher::set_active_repository_watch,
            commands::system::get_platform_capabilities,
            commands::system::set_vibrancy_preference,
            commands::system::detect_external_tools,
            commands::system::open_in_external_tool,
            commands::system::detect_default_scan_paths,
            commands::system::get_app_settings,
            commands::system::update_app_settings,
            commands::system::list_scan_paths,
            commands::system::add_scan_path,
            commands::system::remove_scan_path,
            commands::system::list_scan_exclusions,
            commands::system::add_scan_exclusion,
            commands::system::toggle_scan_exclusion,
            commands::system::complete_onboarding,
            commands::classification::list_classification_rules,
            commands::classification::save_classification_rule,
            commands::classification::delete_classification_rule,
            commands::classification::preview_classification_rules,
            commands::classification::apply_classification_rules,
            commands::classification::list_tags,
            commands::classification::add_repository_tag,
            commands::classification::remove_repository_tag,
            commands::diagnostics::get_diagnostics_snapshot,
            commands::diagnostics::clear_diagnostic_logs,
            commands::safety::get_safety_overview,
            commands::safety::list_snapshots,
            commands::safety::create_manual_snapshot,
            commands::safety::preview_snapshot_restore,
            commands::safety::get_snapshot_diff,
            commands::safety::restore_snapshot,
            commands::safety::toggle_snapshot_pinned,
            commands::safety::delete_snapshot,
            commands::safety::cleanup_expired_snapshots,
            commands::safety::list_operation_history,
            commands::git_write::git_stage_files,
            commands::git_write::git_unstage_files,
            commands::git_write::git_commit,
            commands::git_write::git_switch_branch,
            commands::git_write::git_create_branch,
            commands::git_write::git_delete_branch,
            commands::git_write::git_reset,
            commands::git_write::git_revert,
            commands::git_write::git_merge,
            commands::git_write::git_rebase,
            commands::git_write::git_cherry_pick,
            commands::git_write::git_list_stashes,
            commands::git_write::git_stash_save,
            commands::git_write::git_stash_pop,
            commands::git_write::git_stash_apply,
            commands::git_write::git_stash_drop,
            commands::git_write::git_clean_untracked,
            commands::git_write::git_pull,
            commands::git_write::git_sync_repository,
            commands::git_write::git_push,
            commands::git_write::git_abort_operation,
            commands::visual_git::get_commit_graph,
            commands::visual_git::compare_repository_branches,
            commands::visual_git::get_workspace_diff,
            commands::visual_git::get_branches_range_diff,
            commands::visual_git::get_repository_file_history,
            commands::visual_git::git_stage_hunk,
            commands::visual_git::git_discard_hunk,
            commands::visual_git::git_discard_file,
            commands::visual_git::list_repository_conflicts,
            commands::visual_git::get_repository_conflict_detail,
            commands::visual_git::resolve_repository_conflict,
            commands::visual_git::git_list_tags,
            commands::visual_git::git_create_tag,
            commands::visual_git::git_delete_tag,
            commands::visual_git::list_all_stashes,
            commands::batch::preview_batch_operation,
            commands::batch::execute_batch_operation,
            commands::batch::cancel_batch_job,
            commands::batch::list_batch_jobs,
            commands::batch::run_batch_health_check,
            commands::batch::sync_all_repositories,
            commands::pipeline::list_release_pipelines,
            commands::pipeline::save_release_pipeline,
            commands::pipeline::delete_release_pipeline,
            commands::pipeline::preflight_pipeline_stage,
            commands::pipeline::execute_pipeline_stage,
            commands::pipeline::list_pipeline_runs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running GitPulse");
}

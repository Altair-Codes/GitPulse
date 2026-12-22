use crate::database::Database;
use crate::error::AppResult;
use crate::events::EVENT_PLATFORM_CAPABILITIES;
use crate::models::{
    AppSettings, ColorSchemeSettings, CommitConventionRule, ExternalTool, PlatformCapabilities,
    ScanExclusion, ScanPath, ScanResult, SuggestedScanPath,
};
use crate::platform;
use crate::services::repository::RepositoryCoordinator;
use crate::services::watcher::WatcherEngine;
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsPatch {
    pub theme: Option<String>,
    pub theme_preset: Option<String>,
    pub layout_density: Option<String>,
    pub vibrancy_mode: Option<String>,
    pub poll_interval_secs: Option<u64>,
    pub debounce_ms: Option<u64>,
    pub active_workspace_limit: Option<usize>,
    pub close_to_tray: Option<bool>,
    pub launch_at_login: Option<bool>,
    pub notifications_enabled: Option<bool>,
    pub do_not_disturb: Option<bool>,
    pub notify_on_commit: Option<bool>,
    pub notify_on_branch_change: Option<bool>,
    pub notify_on_anomaly: Option<bool>,
    pub preferred_terminal: Option<String>,
    pub preferred_ide: Option<String>,
    pub custom_cli_command: Option<String>,
    pub onboarding_completed: Option<bool>,
    pub color_scheme: Option<ColorSchemeSettings>,
    pub commit_conventions: Option<Vec<CommitConventionRule>>,
    pub commit_guideline_notes: Option<String>,
}

#[tauri::command]
pub async fn get_platform_capabilities(
    db: State<'_, Database>,
) -> AppResult<PlatformCapabilities> {
    let settings = db.get_app_settings()?;
    Ok(platform::get_platform_capabilities(&settings.vibrancy_mode))
}

#[tauri::command]
pub async fn set_vibrancy_preference(
    app: AppHandle,
    db: State<'_, Database>,
    mode: String,
) -> AppResult<PlatformCapabilities> {
    let mut settings = db.get_app_settings()?;
    settings.vibrancy_mode = mode.clone();
    db.save_app_settings(&settings)?;

    let caps = if let Some(win) = app.get_webview_window("main") {
        platform::apply_window_vibrancy(&win, &mode)
    } else {
        platform::get_platform_capabilities(&mode)
    };

    let _ = app.emit(EVENT_PLATFORM_CAPABILITIES, caps.clone());
    Ok(caps)
}

#[tauri::command]
pub async fn detect_external_tools() -> AppResult<Vec<ExternalTool>> {
    Ok(platform::detect_external_tools())
}

#[tauri::command]
pub async fn open_in_external_tool(
    repo_path: String,
    tool_id: String,
    custom_command: Option<String>,
) -> AppResult<()> {
    platform::open_in_external_tool(&repo_path, &tool_id, custom_command.as_deref())
}

#[tauri::command]
pub async fn detect_default_scan_paths() -> AppResult<Vec<SuggestedScanPath>> {
    Ok(platform::detect_default_scan_paths())
}

#[tauri::command]
pub async fn get_app_settings(db: State<'_, Database>) -> AppResult<AppSettings> {
    db.get_app_settings()
}

#[tauri::command]
pub async fn update_app_settings(
    app: AppHandle,
    db: State<'_, Database>,
    watcher: State<'_, WatcherEngine>,
    patch: AppSettingsPatch,
) -> AppResult<AppSettings> {
    let mut s = db.get_app_settings()?;
    let mut need_watcher_rebuild = false;
    let mut need_vibrancy_sync = false;

    if let Some(v) = patch.theme {
        s.theme = v;
    }
    if let Some(v) = patch.theme_preset {
        s.theme_preset = v;
    }
    if let Some(v) = patch.layout_density {
        s.layout_density = match v.as_str() {
            "compact" | "normal" | "relaxed" => v,
            _ => "normal".to_string(),
        };
    }
    if let Some(v) = patch.vibrancy_mode {
        if s.vibrancy_mode != v {
            s.vibrancy_mode = v;
            need_vibrancy_sync = true;
        }
    }
    if let Some(v) = patch.poll_interval_secs {
        s.poll_interval_secs = v.clamp(15, 600);
        need_watcher_rebuild = true;
    }
    if let Some(v) = patch.debounce_ms {
        s.debounce_ms = v.clamp(500, 1500);
        need_watcher_rebuild = true;
    }
    if let Some(v) = patch.active_workspace_limit {
        s.active_workspace_limit = v.clamp(5, 200);
        need_watcher_rebuild = true;
    }
    if let Some(v) = patch.close_to_tray {
        s.close_to_tray = v;
    }
    if let Some(v) = patch.launch_at_login {
        s.launch_at_login = v;
        let autostart = app.autolaunch();
        if v {
            let _ = autostart.enable();
        } else {
            let _ = autostart.disable();
        }
    }
    if let Some(v) = patch.notifications_enabled {
        s.notifications_enabled = v;
    }
    if let Some(v) = patch.do_not_disturb {
        s.do_not_disturb = v;
    }
    if let Some(v) = patch.notify_on_commit {
        s.notify_on_commit = v;
    }
    if let Some(v) = patch.notify_on_branch_change {
        s.notify_on_branch_change = v;
    }
    if let Some(v) = patch.notify_on_anomaly {
        s.notify_on_anomaly = v;
    }
    if let Some(v) = patch.preferred_terminal {
        s.preferred_terminal = v;
    }
    if let Some(v) = patch.preferred_ide {
        s.preferred_ide = v;
    }
    if let Some(v) = patch.custom_cli_command {
        s.custom_cli_command = v;
    }
    if let Some(v) = patch.onboarding_completed {
        s.onboarding_completed = v;
    }
    if let Some(v) = patch.color_scheme {
        s.color_scheme = v;
    }
    if let Some(v) = patch.commit_conventions {
        s.commit_conventions = v;
    }
    if let Some(v) = patch.commit_guideline_notes {
        s.commit_guideline_notes = v;
    }

    let saved = db.save_app_settings(&s)?;

    if need_vibrancy_sync {
        if let Some(win) = app.get_webview_window("main") {
            let caps = platform::apply_window_vibrancy(&win, &saved.vibrancy_mode);
            let _ = app.emit(EVENT_PLATFORM_CAPABILITIES, caps);
        }
    }
    if need_watcher_rebuild {
        let _ = watcher.rebuild_watches(Some(&app)).await;
    }

    Ok(saved)
}

#[tauri::command]
pub async fn list_scan_paths(db: State<'_, Database>) -> AppResult<Vec<ScanPath>> {
    db.list_scan_paths()
}

#[tauri::command]
pub async fn add_scan_path(
    db: State<'_, Database>,
    path: String,
    max_depth: Option<i64>,
) -> AppResult<ScanPath> {
    db.add_scan_path(&path, max_depth.unwrap_or(6))
}

#[tauri::command]
pub async fn remove_scan_path(db: State<'_, Database>, id: String) -> AppResult<()> {
    db.remove_scan_path(&id)
}

#[tauri::command]
pub async fn list_scan_exclusions(db: State<'_, Database>) -> AppResult<Vec<ScanExclusion>> {
    db.list_scan_exclusions()
}

#[tauri::command]
pub async fn add_scan_exclusion(
    db: State<'_, Database>,
    pattern: String,
) -> AppResult<ScanExclusion> {
    db.add_scan_exclusion(&pattern)
}

#[tauri::command]
pub async fn toggle_scan_exclusion(
    db: State<'_, Database>,
    id: String,
    enabled: bool,
) -> AppResult<()> {
    db.toggle_scan_exclusion(&id, enabled)
}

#[tauri::command]
pub async fn complete_onboarding(
    app: AppHandle,
    db: State<'_, Database>,
    coord: State<'_, RepositoryCoordinator>,
    watcher: State<'_, WatcherEngine>,
    selected_paths: Vec<String>,
) -> AppResult<ScanResult> {
    for p in &selected_paths {
        let _ = db.add_scan_path(p, 6);
    }
    let mut settings = db.get_app_settings()?;
    settings.onboarding_completed = true;
    db.save_app_settings(&settings)?;

    let res = coord.scan_all(None, Some(&app)).await?;
    let _ = watcher.rebuild_watches(Some(&app)).await;
    Ok(res)
}

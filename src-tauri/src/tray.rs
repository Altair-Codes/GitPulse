use crate::database::Database;
use crate::events::{NavigatePayload, EVENT_NAVIGATE};
use crate::services::batch::BatchService;
use crate::services::repository::RepositoryCoordinator;
use crate::services::watcher::WatcherEngine;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

const TRAY_ID: &str = "gitpulse-tray";

pub fn build_tray(
    app: &AppHandle,
    db: &Database,
    coordinator: RepositoryCoordinator,
    watcher: WatcherEngine,
    batch: BatchService,
) -> tauri::Result<()> {
    let menu = create_tray_menu(app, db, false)?;

    #[cfg(target_os = "macos")]
    let icon_bytes = include_bytes!("../icons/trayTemplate@2x.png");
    #[cfg(not(target_os = "macos"))]
    let icon_bytes = include_bytes!("../icons/tray-color.png");

    let icon = Image::from_bytes(icon_bytes)?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("GitPulse · 仓脉")
        .menu(&menu)
        .show_menu_on_left_click(false);

    #[cfg(target_os = "macos")]
    {
        builder = builder.icon_templated(icon);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.icon(icon);
    }

    builder
        .on_menu_event(move |app_handle, event| {
            let id = event.id().as_ref();
            match id {
                "tray-open" => {
                    show_main_window(app_handle);
                }
                "tray-rescan" => {
                    let coord = coordinator.clone();
                    let w = watcher.clone();
                    let h = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = coord.scan_all(None, Some(&h)).await;
                        let _ = w.rebuild_watches(Some(&h)).await;
                    });
                }
                "tray-sync-all" => {
                    let b = batch.clone();
                    let h = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = b.sync_all_repositories(None, false, Some(4), Some(&h)).await;
                    });
                }
                "tray-toggle-watch" => {
                    let w = watcher.clone();
                    let h = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let current = w.status().await.paused;
                        let _ = w.set_paused(!current, Some(&h)).await;
                    });
                }
                "tray-settings" => {
                    show_main_window(app_handle);
                    let _ = app_handle.emit(
                        EVENT_NAVIGATE,
                        NavigatePayload {
                            route: "/settings".to_string(),
                        },
                    );
                }
                "tray-quit" => {
                    app_handle.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn refresh_tray_menu(app: &AppHandle, db: &Database) {
    let app_handle = app.clone();
    let db_clone = db.clone();
    let _ = app.run_on_main_thread(move || {
        let watcher_paused = app_handle
            .try_state::<WatcherEngine>()
            .map(|w| w.is_paused_sync())
            .unwrap_or(false);

        if let Some(tray) = app_handle.tray_by_id(TRAY_ID) {
            if let Ok(menu) = create_tray_menu(&app_handle, &db_clone, watcher_paused) {
                let _ = tray.set_menu(Some(menu));
            }
        }
    });
}

fn create_tray_menu(app: &AppHandle, db: &Database, paused: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let summary = db.get_dashboard_summary().ok();
    let total = summary.as_ref().map(|s| s.total_repositories).unwrap_or(0);
    let today = summary.as_ref().map(|s| s.today_commits).unwrap_or(0);
    let dirty = summary.as_ref().map(|s| s.dirty_repositories).unwrap_or(0);
    let unpushed = summary.as_ref().map(|s| s.unpushed_repositories).unwrap_or(0);

    let status_label = if paused {
        format!("GitPulse · 已暂停监听 ({total} 个仓库)")
    } else {
        format!("GitPulse · 正在监听 {total} 个仓库")
    };

    let item_status = MenuItem::with_id(app, "tray-status", status_label, false, None::<&str>)?;
    let item_today = MenuItem::with_id(
        app,
        "tray-today",
        format!("今日提交：{today} 次"),
        false,
        None::<&str>,
    )?;
    let item_dirty = MenuItem::with_id(
        app,
        "tray-dirty",
        format!("未提交项目：{dirty} 个"),
        false,
        None::<&str>,
    )?;
    let item_unpushed = MenuItem::with_id(
        app,
        "tray-unpushed",
        format!("待推送项目：{unpushed} 个"),
        false,
        None::<&str>,
    )?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let item_open = MenuItem::with_id(app, "tray-open", "打开主界面", true, None::<&str>)?;
    let item_rescan = MenuItem::with_id(app, "tray-rescan", "重新扫描仓库", true, None::<&str>)?;
    let item_sync_all = MenuItem::with_id(app, "tray-sync-all", "一键同步所有仓库", true, None::<&str>)?;
    let item_toggle = MenuItem::with_id(
        app,
        "tray-toggle-watch",
        if paused { "恢复监听" } else { "暂停监听" },
        true,
        None::<&str>,
    )?;
    let item_settings = MenuItem::with_id(app, "tray-settings", "偏好设置", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let item_quit = MenuItem::with_id(app, "tray-quit", "退出 GitPulse", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &item_status,
            &item_today,
            &item_dirty,
            &item_unpushed,
            &sep1,
            &item_open,
            &item_rescan,
            &item_sync_all,
            &item_toggle,
            &item_settings,
            &sep2,
            &item_quit,
        ],
    )
}

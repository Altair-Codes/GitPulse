use crate::database::Database;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub struct NotificationService {
    last_sent: Mutex<HashMap<String, Instant>>,
}

impl NotificationService {
    pub fn new() -> Self {
        Self {
            last_sent: Mutex::new(HashMap::new()),
        }
    }

    pub fn notify_if_allowed(
        &self,
        app: Option<&AppHandle>,
        db: &Database,
        repository_id: Option<&str>,
        event_type: &str,
        title: &str,
        body: &str,
    ) {
        let Ok(settings) = db.get_app_settings() else {
            return;
        };
        if !settings.notifications_enabled || settings.do_not_disturb {
            return;
        }
        let allowed = match event_type {
            "commit" => settings.notify_on_commit,
            "branch_change" => settings.notify_on_branch_change,
            "anomaly" => settings.notify_on_anomaly,
            _ => true,
        };
        if !allowed {
            return;
        }

        // Throttle per repo + event_type (at least 15s cooldown)
        let key = format!("{}:{event_type}", repository_id.unwrap_or("global"));
        if let Ok(mut guard) = self.last_sent.lock() {
            let now = Instant::now();
            if let Some(prev) = guard.get(&key) {
                if now.duration_since(*prev) < Duration::from_secs(15) {
                    return;
                }
            }
            guard.insert(key, now);
        }

        let _ = db.record_notification(repository_id, event_type, title, body);

        if let Some(handle) = app {
            let _ = handle.notification().builder().title(title).body(body).show();
        }
    }
}

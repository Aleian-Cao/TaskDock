use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiAlert {
    pub id: String,
    pub kind: String, // "missed" | "reminder" | "run_done" | "run_failed" | "sync_error"
    pub job_id: Option<String>,
    pub run_id: Option<String>,
    pub title: String,
    pub body: String,
}

pub fn notify(app: &AppHandle, toast_enabled: bool, alert: UiAlert) {
    let _ = app.emit("taskdock-alert", &alert);
    if toast_enabled {
        let _ = app
            .notification()
            .builder()
            .title(&alert.title)
            .body(&alert.body)
            .show();
    }
}


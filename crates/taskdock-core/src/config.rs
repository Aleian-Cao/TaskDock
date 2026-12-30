use crate::models::{AppConfig, LocalVars};
use std::fs;
use std::path::{Path, PathBuf};

pub fn default_app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(local).join("TaskDock");
        }
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join(".taskdock");
    }
    std::env::temp_dir().join("TaskDock")
}

pub fn app_config_path() -> PathBuf {
    default_app_data_dir().join("app-config.json")
}

pub fn db_path() -> PathBuf {
    default_app_data_dir().join("taskdock.db")
}

pub fn load_app_config() -> AppConfig {
    let path = app_config_path();
    let Ok(text) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_app_config(cfg: &AppConfig) -> Result<(), String> {
    let path = app_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    json.push('\n');
    let tmp = path.with_file_name("app-config.json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_local_vars(data_dir: Option<&Path>, fallback_role: &str, fallback_name: &str) -> LocalVars {
    if let Some(dir) = data_dir {
        let p = dir.join("local-vars.json");
        if let Ok(text) = fs::read_to_string(&p) {
            if let Ok(parsed) = serde_json::from_str::<LocalVars>(&text) {
                return parsed;
            }
        }
    }
    LocalVars {
        machine_role: fallback_role.to_string(),
        machine_name: fallback_name.to_string(),
        vars: Default::default(),
    }
}

pub fn save_local_vars(data_dir: &Path, vars: &LocalVars) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let path = data_dir.join("local-vars.json");
    let mut json = serde_json::to_string_pretty(vars).map_err(|e| e.to_string())?;
    json.push('\n');
    let tmp = path.with_file_name("local-vars.json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}


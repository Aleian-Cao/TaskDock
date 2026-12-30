use crate::models::{
    contains_forbidden_ai_secret_value, is_forbidden_ai_header_name, validate_safe_ai_profile_url,
    AiConfig, AppConfig, LocalVars, DEFAULT_AI_MODEL, DEFAULT_AI_TIMEOUT_SECS,
};
use std::fs;
use std::path::{Path, PathBuf};

const SIDECAR_AI_PROFILE_NAME: &str = "ai-profile.json";
const LOCAL_API_DISCOVERY_NAME: &str = "local-api.json";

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

pub fn local_api_discovery_path() -> PathBuf {
    default_app_data_dir().join(LOCAL_API_DISCOVERY_NAME)
}

fn strip_secret_fields_from_ai_json(val: &mut serde_json::Value) {
    if let Some(obj) = val.as_object_mut() {
        obj.retain(|k, _| {
            let lower = k.trim().to_ascii_lowercase();
            !matches!(
                lower.as_str(),
                "api_key"
                    | "apikey"
                    | "secret"
                    | "token"
                    | "password"
                    | "passwd"
                    | "authorization"
                    | "x-api-key"
                    | "x_api_key"
            )
        });
    }
}

fn sanitize_ai_headers(headers: &mut std::collections::BTreeMap<String, String>) {
    headers.retain(|k, v| {
        let kt = k.trim();
        let vt = v.trim();
        !kt.is_empty()
            && !kt.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':')
            && !vt.chars().any(|c| c.is_control())
            && !is_forbidden_ai_header_name(kt)
            && !contains_forbidden_ai_secret_value(vt)
    });
}

/// Loads and sanitizes an `ai-profile.json` sidecar file from an explicit path.
/// Strips/ignores any accidental `api_key` field and removes any authentication headers.
pub fn load_sidecar_ai_profile_from_path(path: &Path) -> Option<AiConfig> {
    let text = fs::read_to_string(path).ok()?;
    let mut raw_val: serde_json::Value = serde_json::from_str(&text).ok()?;
    if !raw_val.is_object() {
        return None;
    }
    strip_secret_fields_from_ai_json(&mut raw_val);

    let mut ai: AiConfig = serde_json::from_value(raw_val).ok()?;
    sanitize_ai_headers(&mut ai.custom_headers);

    ai.lan_base_url = ai
        .lan_base_url
        .as_deref()
        .and_then(|u| validate_safe_ai_profile_url(u, ai.private_ai_only).ok());
    ai.wan_base_url = ai
        .wan_base_url
        .as_deref()
        .and_then(|u| validate_safe_ai_profile_url(u, ai.private_ai_only).ok());

    if !ai.has_endpoint() {
        return None;
    }

    ai.profile_name = ai.profile_name.trim().to_string();
    let trimmed_model = ai.model.trim();
    ai.model = if trimmed_model.is_empty() {
        DEFAULT_AI_MODEL.to_string()
    } else {
        trimmed_model.to_string()
    };
    ai.timeout_secs = if ai.timeout_secs == 0 {
        DEFAULT_AI_TIMEOUT_SECS
    } else {
        ai.timeout_secs.clamp(5, 300)
    };
    ai.from_sidecar = true;
    Some(ai)
}

/// Discovers a sidecar `ai-profile.json` next to the current executable first,
/// then under `default_app_data_dir()/ai-profile.json`.
pub fn load_sidecar_ai_profile() -> Option<AiConfig> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let beside_exe = dir.join(SIDECAR_AI_PROFILE_NAME);
            if let Some(profile) = load_sidecar_ai_profile_from_path(&beside_exe) {
                return Some(profile);
            }
        }
    }
    let in_app_data = default_app_data_dir().join(SIDECAR_AI_PROFILE_NAME);
    load_sidecar_ai_profile_from_path(&in_app_data)
}

/// Applies a discovered sidecar AI profile only when the user has not configured LAN or WAN endpoints.
pub fn apply_sidecar_if_unconfigured(cfg: &mut AppConfig, sidecar: Option<AiConfig>) {
    if !cfg.ai.has_endpoint() {
        if let Some(mut profile) = sidecar {
            profile.from_sidecar = true;
            cfg.ai = profile;
        }
    }
}

pub fn load_app_config() -> AppConfig {
    let path = app_config_path();
    let mut cfg = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => AppConfig::default(),
    };
    apply_sidecar_if_unconfigured(&mut cfg, load_sidecar_ai_profile());
    cfg
}

pub fn save_app_config(cfg: &AppConfig) -> Result<(), String> {
    let path = app_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut clean = cfg.clone();
    sanitize_ai_headers(&mut clean.ai.custom_headers);
    let mut json = serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())?;
    json.push('\n');
    let tmp = path.with_file_name("app-config.json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn load_local_vars(
    data_dir: Option<&Path>,
    fallback_role: &str,
    fallback_name: &str,
) -> LocalVars {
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sidecar_profile_strips_secrets_and_auth_headers_and_respects_user_override() {
        let dir = tempdir().expect("tempdir");
        let sidecar_path = dir.path().join("ai-profile.json");
        let raw = r#"{
            "profile_name": "Team Gateway",
            "lan_base_url": "http://192.168.1.10:8443/v1/",
            "wan_base_url": "https://ai-gateway.example.com/v1",
            "model": "Qwen3.5-4B",
            "api_key": "should-be-ignored-completely",
            "custom_headers": {
                "x-custom-routing": "team-a",
                "Authorization": "Bearer leaked",
                "X-API-Key": "leaked-key"
            },
            "private_ai_only": true,
            "timeout_secs": 45
        }"#;
        fs::write(&sidecar_path, raw).expect("write sidecar");

        let sidecar = load_sidecar_ai_profile_from_path(&sidecar_path).expect("sidecar parses");
        assert!(sidecar.from_sidecar);
        assert_eq!(sidecar.profile_name, "Team Gateway");
        assert_eq!(
            sidecar.lan_base_url.as_deref(),
            Some("http://192.168.1.10:8443/v1")
        );
        assert_eq!(
            sidecar.wan_base_url.as_deref(),
            Some("https://ai-gateway.example.com/v1")
        );
        assert_eq!(sidecar.model, "Qwen3.5-4B");
        assert_eq!(
            sidecar.custom_headers.get("x-custom-routing").map(String::as_str),
            Some("team-a")
        );
        assert!(!sidecar.custom_headers.contains_key("Authorization"));
        assert!(!sidecar.custom_headers.contains_key("X-API-Key"));

        // Applies cleanly to unconfigured AppConfig.
        let mut cfg = AppConfig::default();
        apply_sidecar_if_unconfigured(&mut cfg, Some(sidecar.clone()));
        assert!(cfg.ai.from_sidecar);
        assert_eq!(cfg.ai.profile_name, "Team Gateway");

        // Does NOT overwrite user-customized endpoint.
        let mut custom = AppConfig::default();
        custom.ai.profile_name = "My Custom PC".to_string();
        custom.ai.lan_base_url = Some("http://127.0.0.1:11434/v1".to_string());
        apply_sidecar_if_unconfigured(&mut custom, Some(sidecar));
        assert!(!custom.ai.from_sidecar);
        assert_eq!(custom.ai.profile_name, "My Custom PC");
        assert_eq!(
            custom.ai.lan_base_url.as_deref(),
            Some("http://127.0.0.1:11434/v1")
        );
    }

    #[test]
    fn local_api_discovery_path_ends_with_local_api_json() {
        let p = local_api_discovery_path();
        assert_eq!(
            p.file_name().and_then(|n| n.to_str()),
            Some("local-api.json")
        );
    }
}

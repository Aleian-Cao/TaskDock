use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const FORBIDDEN_NAMES: &[&str] = &["local-vars.json", "app-config.json", ".env"];
const FORBIDDEN_SUFFIXES: &[&str] = &[".env", ".pem", ".key", ".p12", ".pfx", ".zip", ".7z", ".rar"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretFinding {
    pub path: String,
    pub rule: String,
}

fn secret_rules() -> &'static Vec<(&'static str, Regex)> {
    static RULES: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    RULES.get_or_init(|| {
        let pem = format!("-----BEGIN {}", r"[A-Z0-9 ]*PRIVATE KEY-----");
        vec![
            ("PEM_PRIVATE_KEY", Regex::new(&pem).expect("pem regex")),
            (
                "OPENAI_KEY",
                Regex::new(r"\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b").expect("openai"),
            ),
            (
                "ANTHROPIC_KEY",
                Regex::new(r"\bsk-ant-[A-Za-z0-9_-]{24,}\b").expect("anthropic"),
            ),
            (
                "GITHUB_TOKEN",
                Regex::new(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{24,}\b").expect("gh token"),
            ),
            (
                "GITHUB_PAT",
                Regex::new(r"\bgithub_pat_[A-Za-z0-9_]{30,}\b").expect("gh pat"),
            ),
            (
                "GOOGLE_API_KEY",
                Regex::new(r"\bAIza[0-9A-Za-z_-]{30,}\b").expect("google"),
            ),
            (
                "AWS_ACCESS_KEY",
                Regex::new(r"\bAKIA[0-9A-Z]{16}\b").expect("aws"),
            ),
            (
                "SLACK_TOKEN",
                Regex::new(r"\bxox[baprs]-[0-9A-Za-z-]{12,}\b").expect("slack"),
            ),
        ]
    })
}

pub fn scan_text(rel_path: &str, text: &str) -> Vec<SecretFinding> {
    let mut hits = Vec::new();
    for (rule, re) in secret_rules() {
        if re.is_match(text) {
            hits.push(SecretFinding {
                path: rel_path.to_string(),
                rule: (*rule).to_string(),
            });
        }
    }
    hits
}

pub fn scan_file(repo_root: &Path, rel_path: &str) -> Vec<SecretFinding> {
    let lower = rel_path.to_ascii_lowercase().replace('\\', "/");
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);
    if FORBIDDEN_NAMES.contains(&file_name)
        || FORBIDDEN_SUFFIXES.iter().any(|suf| lower.ends_with(suf))
    {
        return vec![SecretFinding {
            path: rel_path.to_string(),
            rule: "FORBIDDEN_FILE".to_string(),
        }];
    }
    let full = repo_root.join(rel_path);
    let Ok(meta) = fs::metadata(&full) else {
        return Vec::new();
    };
    if meta.len() > MAX_FILE_BYTES {
        return vec![SecretFinding {
            path: rel_path.to_string(),
            rule: "FILE_TOO_LARGE_2MB".to_string(),
        }];
    }
    let Ok(bytes) = fs::read(&full) else {
        return Vec::new();
    };
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    scan_text(rel_path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_github_and_anthropic_tokens_without_echoing_value() {
        let fake_gh = format!("{}_{}", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
        let hits = scan_text("clusters/demo.json", &format!(r#"{{"note":"{fake_gh}"}}"#));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].rule, "GITHUB_TOKEN");

        let fake_ant = format!("{}-{}", "sk-ant", "1234567890abcdefghijklmnop");
        let hits2 = scan_text("jobs/a.json", &fake_ant);
        assert!(hits2.iter().any(|h| h.rule == "ANTHROPIC_KEY"));
    }

    #[test]
    fn clean_json_passes_secret_scan() {
        let hits = scan_text(
            "clusters/demo.json",
            r#"{"title":"Review quarterly backup script","notes":"Zero-LLM check"}"#,
        );
        assert!(hits.is_empty());
    }
}


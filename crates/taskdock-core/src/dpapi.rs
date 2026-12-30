use crate::config::default_app_data_dir;
use std::fs;
use std::path::{Path, PathBuf};

const SECRET_FILE_NAME: &str = "ai-secret.dpapi";

#[cfg(windows)]
const DPAPI_ENTROPY: &[u8] = b"TaskDock.AI.ApiKey.v1";

#[cfg(not(windows))]
const FALLBACK_PREFIX: &[u8] = b"TDFB1:";

pub fn ai_secret_path() -> PathBuf {
    default_app_data_dir().join(SECRET_FILE_NAME)
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;

    pub const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[repr(C)]
    pub struct DataBlob {
        pub cb_data: u32,
        pub pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        pub fn CryptProtectData(
            p_data_in: *mut DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *mut DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        pub fn CryptUnprotectData(
            p_data_in: *mut DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *mut DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
        pub fn GetLastError() -> u32;
    }

    pub struct LocalAllocGuard {
        pub ptr: *mut u8,
        pub len: usize,
        pub zero_on_drop: bool,
    }

    impl Drop for LocalAllocGuard {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe {
                    if self.zero_on_drop && self.len > 0 {
                        std::ptr::write_bytes(self.ptr, 0, self.len);
                    }
                    LocalFree(self.ptr as *mut c_void);
                }
            }
        }
    }
}

/// Encrypts raw bytes using user-scoped Windows DPAPI (`CryptProtectData` with `CRYPTPROTECT_UI_FORBIDDEN`).
#[cfg(windows)]
pub fn protect_bytes(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use win32::{CryptProtectData, DataBlob, GetLastError, LocalAllocGuard, CRYPTPROTECT_UI_FORBIDDEN};

    if plaintext.len() > u32::MAX as usize {
        return Err("Secret payload exceeds maximum DPAPI buffer size.".to_string());
    }

    let mut input_buf = plaintext.to_vec();
    let mut in_blob = DataBlob {
        cb_data: input_buf.len() as u32,
        pb_data: if input_buf.is_empty() {
            ptr::null_mut()
        } else {
            input_buf.as_mut_ptr()
        },
    };

    let mut entropy_buf = DPAPI_ENTROPY.to_vec();
    let mut entropy_blob = DataBlob {
        cb_data: entropy_buf.len() as u32,
        pb_data: entropy_buf.as_mut_ptr(),
    };

    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &mut in_blob,
            ptr::null(),
            &mut entropy_blob,
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    // Scrub plaintext copy immediately after encryption call.
    input_buf.fill(0);

    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(format!("Windows DPAPI encryption failed (error code {code})."));
    }

    let _guard = LocalAllocGuard {
        ptr: out_blob.pb_data,
        len: out_blob.cb_data as usize,
        zero_on_drop: false,
    };

    if out_blob.pb_data.is_null() {
        return Ok(Vec::new());
    }

    let slice = unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) };
    Ok(slice.to_vec())
}

/// Decrypts bytes previously protected by [`protect_bytes`] for the current Windows user.
#[cfg(windows)]
pub fn unprotect_bytes(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use std::ptr;
    use win32::{
        CryptUnprotectData, DataBlob, GetLastError, LocalAllocGuard, CRYPTPROTECT_UI_FORBIDDEN,
    };

    if ciphertext.is_empty() {
        return Err("Encrypted DPAPI blob is empty.".to_string());
    }
    if ciphertext.len() > u32::MAX as usize {
        return Err("Encrypted DPAPI blob exceeds maximum buffer size.".to_string());
    }

    let mut input_buf = ciphertext.to_vec();
    let mut in_blob = DataBlob {
        cb_data: input_buf.len() as u32,
        pb_data: input_buf.as_mut_ptr(),
    };

    let mut entropy_buf = DPAPI_ENTROPY.to_vec();
    let mut entropy_blob = DataBlob {
        cb_data: entropy_buf.len() as u32,
        pb_data: entropy_buf.as_mut_ptr(),
    };

    let mut out_blob = DataBlob {
        cb_data: 0,
        pb_data: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &mut in_blob,
            ptr::null_mut(),
            &mut entropy_blob,
            ptr::null_mut(),
            ptr::null_mut(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };

    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(format!("Windows DPAPI decryption failed (error code {code})."));
    }

    let _guard = LocalAllocGuard {
        ptr: out_blob.pb_data,
        len: out_blob.cb_data as usize,
        zero_on_drop: true,
    };

    if out_blob.pb_data.is_null() {
        return Ok(Vec::new());
    }

    let slice = unsafe { std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize) };
    Ok(slice.to_vec())
}

/// Non-Windows portability fallback (encoded blob; Windows uses real OS DPAPI).
#[cfg(not(windows))]
pub fn protect_bytes(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;

    let mut out = Vec::with_capacity(FALLBACK_PREFIX.len() + plaintext.len() * 2);
    out.extend_from_slice(FALLBACK_PREFIX);
    out.extend_from_slice(STANDARD.encode(plaintext).as_bytes());
    Ok(out)
}

/// Non-Windows portability fallback matching [`protect_bytes`].
#[cfg(not(windows))]
pub fn unprotect_bytes(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;

    let Some(rest) = ciphertext.strip_prefix(FALLBACK_PREFIX) else {
        return Err("Invalid secret blob header.".to_string());
    };
    STANDARD
        .decode(rest)
        .map_err(|_| "Corrupt secret blob payload.".to_string())
}

pub fn save_ai_api_key_at(path: &Path, key: &str) -> Result<(), String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err("API key cannot be empty.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("API key contains invalid control characters.".to_string());
    }
    let encrypted = protect_bytes(trimmed.as_bytes())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create secret directory: {e}"))?;
    }
    let tmp = path.with_file_name(format!(
        "{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(SECRET_FILE_NAME)
    ));
    fs::write(&tmp, &encrypted).map_err(|e| format!("Failed to write secret file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| format!("Failed to store secret file: {e}"))?;
    Ok(())
}

pub fn load_ai_api_key_at(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let mut decrypted = unprotect_bytes(&bytes).ok()?;
    let key = String::from_utf8(decrypted.clone()).ok()?;
    decrypted.fill(0);
    let trimmed = key.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn has_ai_api_key_at(path: &Path) -> bool {
    load_ai_api_key_at(path).is_some()
}

pub fn clear_ai_api_key_at(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed to clear AI API key: {e}")),
    }
}

/// Encrypts and persists the user's AI API key in `%LOCALAPPDATA%\TaskDock\ai-secret.dpapi`.
pub fn save_ai_api_key(key: &str) -> Result<(), String> {
    save_ai_api_key_at(&ai_secret_path(), key)
}

/// Loads and decrypts the stored AI API key, returning `None` if absent or unreadable.
pub fn load_ai_api_key() -> Option<String> {
    load_ai_api_key_at(&ai_secret_path())
}

/// Returns `true` if a valid non-empty encrypted AI API key is currently stored.
pub fn has_ai_api_key() -> bool {
    has_ai_api_key_at(&ai_secret_path())
}

/// Removes the stored encrypted AI API key file if present.
pub fn clear_ai_api_key() -> Result<(), String> {
    clear_ai_api_key_at(&ai_secret_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn dpapi_bytes_roundtrip_and_tamper_rejected() {
        let sample = b"example-local-gateway-credential-value-0123456789";
        let encrypted = protect_bytes(sample).expect("protect_bytes succeeds");
        assert_ne!(encrypted, sample, "encrypted output must not equal plaintext");
        assert!(
            !encrypted.windows(sample.len()).any(|w| w == sample),
            "encrypted blob must not contain raw plaintext"
        );

        let decrypted = unprotect_bytes(&encrypted).expect("unprotect_bytes succeeds");
        assert_eq!(decrypted, sample);

        // Corrupting the ciphertext must fail decryption cleanly.
        let mut tampered = encrypted.clone();
        if let Some(last) = tampered.last_mut() {
            *last ^= 0xFF;
        }
        assert!(unprotect_bytes(&tampered).is_err());
        assert!(unprotect_bytes(&[]).is_err());
    }

    #[test]
    fn save_load_has_clear_api_key_lifecycle() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("ai-secret.dpapi");

        assert!(!has_ai_api_key_at(&path));
        assert_eq!(load_ai_api_key_at(&path), None);

        // Reject empty and control-char keys.
        assert!(save_ai_api_key_at(&path, "   ").is_err());
        assert!(save_ai_api_key_at(&path, "key\nwith-newline").is_err());

        // Save, verify ciphertext on disk does not contain plaintext, load back.
        let secret = "td-local-demo-key-9876543210";
        save_ai_api_key_at(&path, &format!("  {secret}  ")).expect("save key");
        assert!(has_ai_api_key_at(&path));
        assert_eq!(load_ai_api_key_at(&path).as_deref(), Some(secret));

        let on_disk = fs::read(&path).expect("read encrypted file");
        assert!(
            !String::from_utf8_lossy(&on_disk).contains(secret),
            "on-disk DPAPI file must never store plaintext key"
        );

        // Overwrite with a new key cleanly.
        let rotated = "td-local-demo-key-rotated-555";
        save_ai_api_key_at(&path, rotated).expect("overwrite key");
        assert_eq!(load_ai_api_key_at(&path).as_deref(), Some(rotated));

        // Clear and confirm idempotent second clear.
        clear_ai_api_key_at(&path).expect("clear key");
        assert!(!has_ai_api_key_at(&path));
        assert_eq!(load_ai_api_key_at(&path), None);
        clear_ai_api_key_at(&path).expect("second clear is idempotent");
    }
}

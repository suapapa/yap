use crate::config::{LLM_PRESETS, STT_PRESETS};
use crate::error::{recover_mutex, AppError};
use std::collections::HashMap;
use std::sync::Mutex;

const KEYRING_SERVICE: &str = "dev.homin.yap";
/// Pre-rename Keychain service used by Yap ≤ identity rename.
const LEGACY_KEYRING_SERVICE: &str = "io.yap.desktop";

pub struct CredentialStore {
    cache: Mutex<HashMap<String, String>>,
}

impl Default for CredentialStore {
    fn default() -> Self {
        let store = Self {
            cache: Mutex::new(HashMap::new()),
        };
        #[cfg(target_os = "macos")]
        {
            if let Err(err) = migrate_legacy_keychain() {
                tracing::warn!("legacy Keychain migration skipped: {err}");
            }
        }
        store
    }
}

impl CredentialStore {
    pub fn get_stt_key(&self, provider: &str) -> Option<String> {
        self.get_secret(&format!("stt:{provider}"))
    }

    pub fn set_stt_key(&self, provider: &str, value: &str) -> Result<(), AppError> {
        self.set_secret(&format!("stt:{provider}"), value)
    }

    pub fn get_llm_key(&self, provider: &str) -> Option<String> {
        self.get_secret(&format!("llm:{provider}"))
    }

    pub fn set_llm_key(&self, provider: &str, value: &str) -> Result<(), AppError> {
        self.set_secret(&format!("llm:{provider}"), value)
    }

    fn get_secret(&self, account: &str) -> Option<String> {
        {
            let guard = recover_mutex(&self.cache, "credential_cache");
            if let Some(val) = guard.get(account) {
                return (!val.trim().is_empty()).then(|| val.clone());
            }
        }
        let val = read_keyring(account).unwrap_or_default();
        recover_mutex(&self.cache, "credential_cache").insert(account.to_string(), val.clone());
        (!val.trim().is_empty()).then_some(val)
    }

    fn set_secret(&self, account: &str, value: &str) -> Result<(), AppError> {
        let trimmed = value.trim().to_string();
        write_keyring(account, &trimmed)?;
        recover_mutex(&self.cache, "credential_cache").insert(account.to_string(), trimmed);
        Ok(())
    }
}

fn known_keyring_accounts() -> Vec<String> {
    STT_PRESETS
        .iter()
        .map(|p| format!("stt:{}", p.id))
        .chain(LLM_PRESETS.iter().map(|p| format!("llm:{}", p.id)))
        .collect()
}

/// Copy non-empty secrets from `io.yap.desktop` → `dev.homin.yap`, then delete
/// the legacy entries. Skips accounts that already exist under the new service.
#[cfg(target_os = "macos")]
fn migrate_legacy_keychain() -> Result<(), AppError> {
    let mut migrated = 0usize;
    for account in known_keyring_accounts() {
        let existing = read_keyring_service(KEYRING_SERVICE, &account)?;
        if !existing.trim().is_empty() {
            continue;
        }
        let legacy = read_keyring_service(LEGACY_KEYRING_SERVICE, &account)?;
        if legacy.trim().is_empty() {
            continue;
        }
        write_keyring_service(KEYRING_SERVICE, &account, &legacy)?;
        // Best-effort cleanup of the old service entry.
        let _ = write_keyring_service(LEGACY_KEYRING_SERVICE, &account, "");
        migrated += 1;
    }
    if migrated > 0 {
        tracing::info!(
            "migrated {migrated} Keychain secret(s) from {LEGACY_KEYRING_SERVICE} → {KEYRING_SERVICE}"
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn read_keyring(account: &str) -> Result<String, AppError> {
    read_keyring_service(KEYRING_SERVICE, account)
}

#[cfg(not(target_os = "macos"))]
fn read_keyring(_account: &str) -> Result<String, AppError> {
    Ok(String::new())
}

#[cfg(target_os = "macos")]
fn write_keyring(account: &str, value: &str) -> Result<(), AppError> {
    write_keyring_service(KEYRING_SERVICE, account, value)
}

#[cfg(not(target_os = "macos"))]
fn write_keyring(_account: &str, _value: &str) -> Result<(), AppError> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn read_keyring_service(service: &str, account: &str) -> Result<String, AppError> {
    let entry = keyring::Entry::new(service, account)
        .map_err(|e| AppError::Config(format!("Keychain error: {e}")))?;
    match entry.get_password() {
        Ok(pw) => Ok(pw),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(e) => Err(AppError::Config(format!("Keychain read failed: {e}"))),
    }
}

#[cfg(target_os = "macos")]
fn write_keyring_service(service: &str, account: &str, value: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(service, account)
        .map_err(|e| AppError::Config(format!("Keychain error: {e}")))?;
    if value.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Config(format!("Keychain delete failed: {e}"))),
        }
    } else {
        entry
            .set_password(value)
            .map_err(|e| AppError::Config(format!("Keychain write failed: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::known_keyring_accounts;

    #[test]
    fn known_accounts_cover_stt_and_llm_presets() {
        let accounts = known_keyring_accounts();
        assert!(accounts.iter().any(|a| a == "stt:openai-whisper"));
        assert!(accounts.iter().any(|a| a == "llm:openai"));
        assert!(accounts.iter().any(|a| a.starts_with("stt:")));
        assert!(accounts.iter().any(|a| a.starts_with("llm:")));
    }
}

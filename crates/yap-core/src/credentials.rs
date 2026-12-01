use crate::error::{recover_mutex, AppError};
use std::collections::HashMap;
use std::sync::Mutex;

const KEYRING_SERVICE: &str = "io.yap.desktop";

pub struct CredentialStore {
    cache: Mutex<HashMap<String, String>>,
}

impl Default for CredentialStore {
    fn default() -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
        }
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

#[cfg(target_os = "macos")]
fn read_keyring(account: &str) -> Result<String, AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)
        .map_err(|e| AppError::Config(format!("Keychain error: {e}")))?;
    match entry.get_password() {
        Ok(pw) => Ok(pw),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(e) => Err(AppError::Config(format!("Keychain read failed: {e}"))),
    }
}

#[cfg(not(target_os = "macos"))]
fn read_keyring(_account: &str) -> Result<String, AppError> {
    Ok(String::new())
}

#[cfg(target_os = "macos")]
fn write_keyring(account: &str, value: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)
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

#[cfg(not(target_os = "macos"))]
fn write_keyring(_account: &str, _value: &str) -> Result<(), AppError> {
    Ok(())
}

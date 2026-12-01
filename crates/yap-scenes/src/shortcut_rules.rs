use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ShortcutBinding {
    pub modifiers: Vec<String>,
    pub primary: String,
}

impl ShortcutBinding {
    pub fn new(modifiers: Vec<String>, primary: impl Into<String>) -> Self {
        Self {
            modifiers,
            primary: primary.into(),
        }
    }

    pub fn format_combo(&self) -> String {
        if self.primary.trim().is_empty() {
            return String::new();
        }
        let mut parts: Vec<&str> = self.modifiers.iter().map(String::as_str).collect();
        parts.push(self.primary.as_str());
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutRuleError {
    AlphanumericOnly,
    TooManyKeys,
    SystemReserved,
    ConsecutiveLetters,
    ConsecutiveNumbers,
    AlreadyInUse,
}

impl ShortcutRuleError {
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::AlphanumericOnly => "shortcuts.errorAlphanumeric",
            Self::TooManyKeys => "shortcuts.errorTooMany",
            Self::SystemReserved => "shortcuts.errorReserved",
            Self::ConsecutiveLetters => "shortcuts.errorConsecutiveLetters",
            Self::ConsecutiveNumbers => "shortcuts.errorConsecutiveNumbers",
            Self::AlreadyInUse => "shortcuts.errorInUse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformKind {
    MacOs,
    Windows,
    Other,
}

const MAX_KEYS: usize = 3;

fn canonical_key(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    match lower.as_str() {
        "option" | "alt" | "leftoption" | "leftalt" => "alt".to_string(),
        "command" | "cmd" | "super" | "leftcmd" => "cmd".to_string(),
        "control" | "ctrl" | "leftctrl" => "ctrl".to_string(),
        "shift" => "shift".to_string(),
        _ => lower,
    }
}

fn keys_of(binding: &ShortcutBinding) -> Vec<String> {
    let mut keys = binding.modifiers.clone();
    keys.push(binding.primary.clone());
    keys
}

fn identity(keys: &[String]) -> String {
    let mut parts: Vec<String> = keys.iter().map(|k| canonical_key(k)).collect();
    parts.sort();
    parts.join("+")
}

fn is_reserved(id: &str) -> bool {
    const RESERVED: &[&str] = &[
        "cmd+c",
        "cmd+v",
        "cmd+x",
        "cmd+a",
        "cmd+s",
        "cmd+z",
        "cmd+y",
        "cmd+w",
        "cmd+q",
        "cmd+r",
        "cmd+n",
        "cmd+o",
        "cmd+f",
        "cmd+g",
        "cmd+h",
        "cmd+tab",
        "cmd+leftshift+tab",
        "cmd+shift+tab",
        "cmd+space",
        "alt+cmd+escape",
        "cmd+,",
        "ctrl+c",
        "ctrl+v",
        "ctrl+x",
        "ctrl+a",
        "ctrl+s",
        "ctrl+z",
        "ctrl+y",
        "ctrl+w",
        "ctrl+q",
        "ctrl+r",
        "ctrl+n",
        "ctrl+o",
        "ctrl+f",
        "ctrl+g",
        "ctrl+tab",
        "ctrl+leftshift+tab",
        "ctrl+shift+tab",
        "alt+tab",
        "alt+f4",
        "f1",
        "f2",
        "f3",
        "f4",
        "f5",
        "f6",
        "f7",
        "f8",
        "f9",
        "f10",
        "f11",
        "f12",
        "escape",
        "enter",
        "return",
        "delete",
        "backspace",
        "tab",
        "space",
        "capslock",
        "pause",
    ];
    RESERVED.iter().any(|&raw| {
        let parts: Vec<String> = raw.split('+').map(str::to_string).collect();
        identity(&parts) == id
    })
}

fn has_consecutive(values: &mut [u32]) -> bool {
    values.sort_unstable();
    values.windows(2).any(|w| w[1] - w[0] == 1)
}

pub fn native_shortcut_error_key(
    binding: &ShortcutBinding,
    platform: Option<PlatformKind>,
) -> Option<&'static str> {
    let keys = keys_of(binding);
    let present_native: Vec<&str> = keys
        .iter()
        .map(String::as_str)
        .filter(|k| matches!(k.to_ascii_lowercase().as_str(), "fn" | "rightalt"))
        .collect();

    if let Some(plat) = platform {
        let bad_plat = present_native.iter().any(|k| {
            if k.eq_ignore_ascii_case("fn") {
                plat != PlatformKind::MacOs
            } else {
                plat != PlatformKind::Windows
            }
        });
        if bad_plat {
            return Some("shortcuts.errorPlatform");
        }
    }

    let primary_lower = binding.primary.to_ascii_lowercase();
    if matches!(primary_lower.as_str(), "fn" | "rightalt") {
        return if binding.modifiers.is_empty() {
            None
        } else {
            Some("shortcuts.errorNativeCombination")
        };
    }

    let has_native_mod = binding
        .modifiers
        .iter()
        .any(|m| matches!(m.to_ascii_lowercase().as_str(), "fn" | "rightalt"));
    if !has_native_mod {
        return None;
    }

    let valid_combo = binding.modifiers.len() == 1
        && (matches!(primary_lower.as_str(), "space" | "leftshift")
            || (primary_lower == "rightshift"
                && binding.modifiers[0].eq_ignore_ascii_case("rightalt")));
    if valid_combo {
        None
    } else {
        Some("shortcuts.errorNativeCombination")
    }
}

pub fn validate_shortcut(
    binding: &ShortcutBinding,
    in_use: &[ShortcutBinding],
) -> Option<ShortcutRuleError> {
    let keys = keys_of(binding);
    if keys
        .iter()
        .all(|k| k.len() == 1 && (k.as_bytes()[0].is_ascii_alphanumeric() || k == "`"))
    {
        return Some(ShortcutRuleError::AlphanumericOnly);
    }
    if keys.len() > MAX_KEYS {
        return Some(ShortcutRuleError::TooManyKeys);
    }
    let id = identity(&keys);
    if is_reserved(&id) {
        return Some(ShortcutRuleError::SystemReserved);
    }

    let singles: Vec<&str> = keys
        .iter()
        .map(String::as_str)
        .filter(|k| k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric())
        .collect();
    if singles.len() >= 2 {
        let mut letters: Vec<u32> = singles
            .iter()
            .filter(|k| k.as_bytes()[0].is_ascii_alphabetic())
            .map(|k| u32::from(k.as_bytes()[0].to_ascii_lowercase()))
            .collect();
        if letters.len() >= 2 && has_consecutive(&mut letters) {
            return Some(ShortcutRuleError::ConsecutiveLetters);
        }
        let mut digits: Vec<u32> = singles
            .iter()
            .filter(|k| k.as_bytes()[0].is_ascii_digit())
            .map(|k| u32::from(k.as_bytes()[0] - b'0'))
            .collect();
        if digits.len() >= 2 && has_consecutive(&mut digits) {
            return Some(ShortcutRuleError::ConsecutiveNumbers);
        }
    }

    if in_use.iter().any(|other| identity(&keys_of(other)) == id) {
        return Some(ShortcutRuleError::AlreadyInUse);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_reserved_and_alphanumeric_only() {
        let copy = ShortcutBinding::new(vec!["Command".into()], "C");
        assert_eq!(
            validate_shortcut(&copy, &[]),
            Some(ShortcutRuleError::SystemReserved)
        );
        let plain = ShortcutBinding::new(vec![], "a");
        assert_eq!(
            validate_shortcut(&plain, &[]),
            Some(ShortcutRuleError::AlphanumericOnly)
        );
    }

    #[test]
    fn allows_fn_and_fn_space_on_macos() {
        let fn_key = ShortcutBinding::new(vec![], "Fn");
        assert_eq!(
            native_shortcut_error_key(&fn_key, Some(PlatformKind::MacOs)),
            None
        );
        let fn_space = ShortcutBinding::new(vec!["Fn".into()], "Space");
        assert_eq!(
            native_shortcut_error_key(&fn_space, Some(PlatformKind::MacOs)),
            None
        );
        assert_eq!(
            native_shortcut_error_key(&fn_space, Some(PlatformKind::Windows)),
            Some("shortcuts.errorPlatform")
        );
    }
}

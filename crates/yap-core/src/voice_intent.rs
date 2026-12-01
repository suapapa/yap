use crate::events::VoiceMode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceIntentKind {
    DictateInsert,
    EditSelection,
    TranslateInsert,
    TranslateSelection,
    Ask,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceIntent {
    pub kind: VoiceIntentKind,
    pub target_lang: Option<String>,
}

impl VoiceIntent {
    pub fn resolve(
        mode: VoiceMode,
        has_selection: bool,
        translate_enabled: bool,
        target_lang: &str,
    ) -> Self {
        let kind = match mode {
            VoiceMode::Ask => VoiceIntentKind::Ask,
            VoiceMode::Translate => {
                if has_selection {
                    VoiceIntentKind::TranslateSelection
                } else {
                    VoiceIntentKind::TranslateInsert
                }
            }
            VoiceMode::Dictation => {
                if translate_enabled {
                    if has_selection {
                        VoiceIntentKind::TranslateSelection
                    } else {
                        VoiceIntentKind::TranslateInsert
                    }
                } else if has_selection {
                    VoiceIntentKind::EditSelection
                } else {
                    VoiceIntentKind::DictateInsert
                }
            }
        };
        Self {
            kind,
            target_lang: Some(target_lang.to_string()),
        }
    }

    pub fn translation_target<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.target_lang.as_deref().unwrap_or(fallback)
    }

    pub fn is_translation(&self) -> bool {
        matches!(
            self.kind,
            VoiceIntentKind::TranslateInsert | VoiceIntentKind::TranslateSelection
        )
    }
}

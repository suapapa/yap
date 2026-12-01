use crate::app_detector::ContextFamily;
use crate::error::AppError;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use yap_scenes::scenes::CustomScene;
use yap_scenes::shortcut_rules::ShortcutBinding;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    #[default]
    AutoKeyboard,
    ClipboardPaste,
    CopyOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyMode {
    #[default]
    Hold,
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PolishStyle {
    Off,
    Minimal,
    #[default]
    Clean,
    Structured,
    Professional,
    Custom,
}

impl PolishStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Minimal => "minimal",
            Self::Clean => "clean",
            Self::Structured => "structured",
            Self::Professional => "professional",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FamilySceneAssignment {
    pub family: ContextFamily,
    pub scene_id: String,
}

impl Default for FamilySceneAssignment {
    fn default() -> Self {
        Self {
            family: ContextFamily::General,
            scene_id: "builtin_clean_dictation".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonalizationConfig {
    pub polish_style: PolishStyle,
    pub personal_style_prompt: String,
    pub custom_prompt: String,
    pub active_scene_id: String,
    pub custom_scenes: Vec<CustomScene>,
    pub family_assignments: Vec<FamilySceneAssignment>,
    pub context_adaptation_enabled: bool,
    pub language_variants: BTreeMap<String, String>,
}

impl Default for PersonalizationConfig {
    fn default() -> Self {
        Self {
            polish_style: PolishStyle::Clean,
            personal_style_prompt: String::new(),
            custom_prompt: String::new(),
            active_scene_id: "builtin_clean_dictation".to_string(),
            custom_scenes: Vec::new(),
            family_assignments: Vec::new(),
            context_adaptation_enabled: true,
            language_variants: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeyConfig {
    pub dictation: ShortcutBinding,
    pub ask: ShortcutBinding,
    pub translate: ShortcutBinding,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            dictation: ShortcutBinding::new(vec![], "Fn"),
            ask: ShortcutBinding::new(vec!["Fn".into()], "Space"),
            translate: ShortcutBinding::new(vec!["Fn".into()], "LeftShift"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    // STT
    pub stt_provider: String,
    pub stt_language: Option<String>,
    pub custom_whisper_base_url: String,
    pub custom_whisper_model: String,

    // LLM
    pub polish_enabled: bool,
    pub llm_provider: String,
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_max_tokens: u32,
    pub llm_temperature: f64,

    // Voice & Hotkeys
    pub hotkeys: HotkeyConfig,
    pub hotkey_mode: HotkeyMode,
    pub microphone_device: Option<String>,
    pub max_recording_seconds: u32,

    // Output & Selection
    pub output_mode: OutputMode,
    pub selected_text_context_enabled: bool,
    pub translate_enabled: bool,
    pub target_lang: String,
    pub capsule_auto_hide: bool,

    // History & UI
    pub history_enabled: bool,
    pub save_recording_audio: bool,
    pub history_retention_days: u32,
    pub history_max_entries: u32,
    pub ui_language: String,
    pub theme: ThemePreference,

    // Personalization
    pub personalization: PersonalizationConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            stt_provider: "apple-speech".to_string(),
            stt_language: None,
            custom_whisper_base_url: "http://localhost:8000/v1".to_string(),
            custom_whisper_model: "Systran/faster-whisper-large-v3".to_string(),
            polish_enabled: true,
            llm_provider: "ollama".to_string(),
            llm_base_url: "http://localhost:11434/v1".to_string(),
            llm_model: "qwen2.5:7b".to_string(),
            llm_max_tokens: 4096,
            llm_temperature: 0.3,
            hotkeys: HotkeyConfig::default(),
            hotkey_mode: HotkeyMode::Hold,
            microphone_device: None,
            max_recording_seconds: 180,
            output_mode: OutputMode::AutoKeyboard,
            selected_text_context_enabled: true,
            translate_enabled: false,
            target_lang: "en".to_string(),
            capsule_auto_hide: true,
            history_enabled: true,
            save_recording_audio: true,
            history_retention_days: 90,
            history_max_entries: 5000,
            ui_language: "ko".to_string(),
            theme: ThemePreference::System,
            personalization: PersonalizationConfig::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SttProviderPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub is_local: bool,
    pub requires_key: bool,
    pub default_base_url: &'static str,
    pub default_model: &'static str,
}

pub const STT_PRESETS: &[SttProviderPreset] = &[
    SttProviderPreset {
        id: "apple-speech",
        label: "Apple Speech (macOS)",
        is_local: true,
        requires_key: false,
        default_base_url: "",
        default_model: "on-device",
    },
    SttProviderPreset {
        id: "custom-whisper",
        label: "Local / Custom Whisper",
        is_local: true,
        requires_key: false,
        default_base_url: "http://localhost:8000/v1",
        default_model: "Systran/faster-whisper-large-v3",
    },
    SttProviderPreset {
        id: "openai-whisper",
        label: "OpenAI Whisper",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.openai.com/v1",
        default_model: "whisper-1",
    },
    SttProviderPreset {
        id: "groq-whisper",
        label: "Groq Whisper",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.groq.com/openai/v1",
        default_model: "whisper-large-v3-turbo",
    },
    SttProviderPreset {
        id: "deepgram",
        label: "Deepgram Nova-3",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.deepgram.com",
        default_model: "nova-3",
    },
    SttProviderPreset {
        id: "assemblyai",
        label: "AssemblyAI",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.assemblyai.com",
        default_model: "universal",
    },
    SttProviderPreset {
        id: "glm-asr",
        label: "Zhipu GLM-ASR",
        is_local: false,
        requires_key: true,
        default_base_url: "https://open.bigmodel.cn/api/paas/v4",
        default_model: "glm-asr-2512",
    },
    SttProviderPreset {
        id: "siliconflow",
        label: "SiliconFlow",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.siliconflow.cn/v1",
        default_model: "FunAudioLLM/SenseVoiceSmall",
    },
];

#[derive(Debug, Clone)]
pub struct LlmProviderPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub is_local: bool,
    pub requires_key: bool,
    pub default_base_url: &'static str,
    pub default_model: &'static str,
}

pub const LLM_PRESETS: &[LlmProviderPreset] = &[
    LlmProviderPreset {
        id: "ollama",
        label: "Ollama (Local)",
        is_local: true,
        requires_key: false,
        default_base_url: "http://localhost:11434/v1",
        default_model: "qwen2.5:7b",
    },
    LlmProviderPreset {
        id: "local-openai",
        label: "Local OpenAI-Compat (LM Studio / llama.cpp / MLX)",
        is_local: true,
        requires_key: false,
        default_base_url: "http://localhost:1234/v1",
        default_model: "local-model",
    },
    LlmProviderPreset {
        id: "openai",
        label: "OpenAI",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o-mini",
    },
    LlmProviderPreset {
        id: "gemini",
        label: "Google Gemini",
        is_local: false,
        requires_key: true,
        default_base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        default_model: "gemini-2.5-flash",
    },
    LlmProviderPreset {
        id: "claude",
        label: "Anthropic Claude",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.anthropic.com/v1",
        default_model: "claude-3-5-haiku-latest",
    },
    LlmProviderPreset {
        id: "groq",
        label: "Groq",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.groq.com/openai/v1",
        default_model: "llama-3.3-70b-versatile",
    },
    LlmProviderPreset {
        id: "deepseek",
        label: "DeepSeek",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
    },
    LlmProviderPreset {
        id: "zhipu",
        label: "Zhipu GLM",
        is_local: false,
        requires_key: true,
        default_base_url: "https://open.bigmodel.cn/api/paas/v4",
        default_model: "glm-4.7",
    },
    LlmProviderPreset {
        id: "moonshot",
        label: "Moonshot",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.moonshot.cn/v1",
        default_model: "moonshot-v1-8k",
    },
    LlmProviderPreset {
        id: "qwen",
        label: "Qwen (DashScope)",
        is_local: false,
        requires_key: true,
        default_base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        default_model: "qwen-plus",
    },
    LlmProviderPreset {
        id: "doubao",
        label: "Volcengine Doubao",
        is_local: false,
        requires_key: true,
        default_base_url: "https://ark.cn-beijing.volces.com/api/v3",
        default_model: "doubao-pro-32k",
    },
    LlmProviderPreset {
        id: "siliconflow",
        label: "SiliconFlow",
        is_local: false,
        requires_key: true,
        default_base_url: "https://api.siliconflow.cn/v1",
        default_model: "Qwen/Qwen2.5-7B-Instruct",
    },
    LlmProviderPreset {
        id: "openrouter",
        label: "OpenRouter",
        is_local: false,
        requires_key: true,
        default_base_url: "https://openrouter.ai/api/v1",
        default_model: "openai/gpt-4o-mini",
    },
];

pub fn app_data_dir() -> Result<PathBuf, AppError> {
    let dirs = ProjectDirs::from("io", "yap", "yap")
        .ok_or_else(|| AppError::Config("Could not resolve application data directory".into()))?;
    let dir = dirs.data_dir().to_path_buf();
    fs::create_dir_all(&dir).map_err(|e| AppError::Config(e.to_string()))?;
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf, AppError> {
    Ok(app_data_dir()?.join("config.json"))
}

pub fn load_config() -> Result<AppConfig, AppError> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = fs::read_to_string(&path).map_err(|e| AppError::Config(e.to_string()))?;
    let cfg: AppConfig = serde_json::from_str(&raw)?;
    Ok(cfg)
}

pub fn save_config(config: &AppConfig) -> Result<(), AppError> {
    let path = config_path()?;
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_string_pretty(config)?;
    fs::write(&tmp, data).map_err(|e| AppError::Config(e.to_string()))?;
    fs::rename(&tmp, &path).map_err(|e| AppError::Config(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_local_first_without_cloud() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.stt_provider, "apple-speech");
        assert_eq!(cfg.llm_provider, "ollama");
        assert!(cfg.llm_base_url.contains("localhost:11434"));
        assert!(!STT_PRESETS.iter().any(|p| p.id == "cloud"));
        assert!(!LLM_PRESETS.iter().any(|p| p.id == "cloud"));
    }
}

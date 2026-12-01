use crate::error::AppError;

pub const APPLE_SPEECH_PROVIDER: &str = "apple-speech";
pub const CUSTOM_WHISPER_PROVIDER: &str = "custom-whisper";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SttLanguagePreset {
    /// ISO-639-1 code sent to Whisper/STT providers (e.g. `"ko"`, `"en"`),
    /// or `""` for Auto Detect (`None` in `AppConfig::stt_language`).
    pub code: &'static str,
    /// Native display name (empty for Auto Detect; resolved via UI i18n).
    pub native_label: &'static str,
    /// English display name used for fallback and search matching.
    pub english_label: &'static str,
}

pub const STT_LANGUAGE_PRESETS: &[SttLanguagePreset] = &[
    SttLanguagePreset {
        code: "",
        native_label: "",
        english_label: "Auto Detect",
    },
    SttLanguagePreset {
        code: "ko",
        native_label: "한국어",
        english_label: "Korean",
    },
    SttLanguagePreset {
        code: "en",
        native_label: "English",
        english_label: "English",
    },
    SttLanguagePreset {
        code: "ja",
        native_label: "日本語",
        english_label: "Japanese",
    },
    SttLanguagePreset {
        code: "zh",
        native_label: "中文",
        english_label: "Chinese",
    },
    SttLanguagePreset {
        code: "es",
        native_label: "Español",
        english_label: "Spanish",
    },
    SttLanguagePreset {
        code: "fr",
        native_label: "Français",
        english_label: "French",
    },
    SttLanguagePreset {
        code: "de",
        native_label: "Deutsch",
        english_label: "German",
    },
    SttLanguagePreset {
        code: "pt",
        native_label: "Português",
        english_label: "Portuguese",
    },
    SttLanguagePreset {
        code: "ru",
        native_label: "Русский",
        english_label: "Russian",
    },
    SttLanguagePreset {
        code: "it",
        native_label: "Italiano",
        english_label: "Italian",
    },
    SttLanguagePreset {
        code: "nl",
        native_label: "Nederlands",
        english_label: "Dutch",
    },
    SttLanguagePreset {
        code: "ar",
        native_label: "العربية",
        english_label: "Arabic",
    },
    SttLanguagePreset {
        code: "hi",
        native_label: "हिन्दी",
        english_label: "Hindi",
    },
    SttLanguagePreset {
        code: "th",
        native_label: "ไทย",
        english_label: "Thai",
    },
    SttLanguagePreset {
        code: "vi",
        native_label: "Tiếng Việt",
        english_label: "Vietnamese",
    },
    SttLanguagePreset {
        code: "tr",
        native_label: "Türkçe",
        english_label: "Turkish",
    },
    SttLanguagePreset {
        code: "pl",
        native_label: "Polski",
        english_label: "Polish",
    },
    SttLanguagePreset {
        code: "uk",
        native_label: "Українська",
        english_label: "Ukrainian",
    },
    SttLanguagePreset {
        code: "id",
        native_label: "Bahasa Indonesia",
        english_label: "Indonesian",
    },
    SttLanguagePreset {
        code: "ms",
        native_label: "Bahasa Melayu",
        english_label: "Malay",
    },
    SttLanguagePreset {
        code: "sv",
        native_label: "Svenska",
        english_label: "Swedish",
    },
    SttLanguagePreset {
        code: "da",
        native_label: "Dansk",
        english_label: "Danish",
    },
    SttLanguagePreset {
        code: "fi",
        native_label: "Suomi",
        english_label: "Finnish",
    },
    SttLanguagePreset {
        code: "no",
        native_label: "Norsk",
        english_label: "Norwegian",
    },
    SttLanguagePreset {
        code: "cs",
        native_label: "Čeština",
        english_label: "Czech",
    },
    SttLanguagePreset {
        code: "el",
        native_label: "Ελληνικά",
        english_label: "Greek",
    },
    SttLanguagePreset {
        code: "he",
        native_label: "עברית",
        english_label: "Hebrew",
    },
    SttLanguagePreset {
        code: "hu",
        native_label: "Magyar",
        english_label: "Hungarian",
    },
    SttLanguagePreset {
        code: "ro",
        native_label: "Română",
        english_label: "Romanian",
    },
    SttLanguagePreset {
        code: "ca",
        native_label: "Català",
        english_label: "Catalan",
    },
    SttLanguagePreset {
        code: "hr",
        native_label: "Hrvatski",
        english_label: "Croatian",
    },
    SttLanguagePreset {
        code: "sk",
        native_label: "Slovenčina",
        english_label: "Slovak",
    },
    SttLanguagePreset {
        code: "ta",
        native_label: "தமிழ்",
        english_label: "Tamil",
    },
    SttLanguagePreset {
        code: "tl",
        native_label: "Tagalog",
        english_label: "Tagalog",
    },
    SttLanguagePreset {
        code: "bg",
        native_label: "Български",
        english_label: "Bulgarian",
    },
    SttLanguagePreset {
        code: "bn",
        native_label: "বাংলা",
        english_label: "Bengali",
    },
    SttLanguagePreset {
        code: "fa",
        native_label: "فارسی",
        english_label: "Persian",
    },
    SttLanguagePreset {
        code: "sr",
        native_label: "Српски",
        english_label: "Serbian",
    },
    SttLanguagePreset {
        code: "ur",
        native_label: "اردو",
        english_label: "Urdu",
    },
];

/// Normalizes a configured STT input language, treating empty strings, `"auto"`,
/// and `"multi"` as automatic language detection (`None`).
pub fn normalize_stt_language(language: Option<&str>) -> Option<String> {
    let trimmed = language?.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("auto")
        || trimmed.eq_ignore_ascii_case("multi")
    {
        return None;
    }
    Some(trimmed.to_string())
}

/// Normalizes a configured STT input language to the lowercase primary ISO-639-1
/// subtag expected by OpenAI Whisper-compatible endpoints (e.g. `"ko-KR"` -> `"ko"`).
pub fn normalize_whisper_language(language: Option<&str>) -> Option<String> {
    let normalized = normalize_stt_language(language)?;
    let primary = normalized.split(['-', '_']).next().unwrap_or("").trim();
    if primary.is_empty() {
        None
    } else {
        Some(primary.to_ascii_lowercase())
    }
}

#[derive(Debug, Clone)]
pub struct WhisperCompatConfig {
    pub provider_name: String,
    pub endpoint: String,
    pub model: String,
    pub extra_fields: Vec<(String, String)>,
    pub api_key_required: bool,
}

pub fn normalize_custom_whisper_endpoint(base_url: &str) -> Result<String, AppError> {
    let trimmed = base_url.trim();
    if trimmed.is_empty() {
        return Err(AppError::Config(
            "Base URL is required for Local / Custom Whisper".into(),
        ));
    }

    let mut parsed = url::Url::parse(trimmed)
        .map_err(|_| AppError::Config("Base URL must be a valid URL".into()))?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(AppError::Config(
            "Base URL must start with http:// or https://".into(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Config(
            "Base URL must not include credentials".into(),
        ));
    }

    let normalized_path = parsed.path().trim_end_matches('/').to_string();
    if normalized_path.ends_with("/audio/transcriptions") {
        parsed.set_path(&normalized_path);
    } else {
        parsed.set_path(&format!("{normalized_path}/audio/transcriptions"));
    }
    Ok(parsed.to_string())
}

pub fn build_custom_whisper_config(
    base_url: &str,
    model: &str,
) -> Result<WhisperCompatConfig, AppError> {
    let model = model.trim();
    if model.is_empty() {
        return Err(AppError::Config(
            "Model is required for Local / Custom Whisper".into(),
        ));
    }
    Ok(WhisperCompatConfig {
        provider_name: CUSTOM_WHISPER_PROVIDER.to_string(),
        endpoint: normalize_custom_whisper_endpoint(base_url)?,
        model: model.to_string(),
        extra_fields: Vec::new(),
        api_key_required: false,
    })
}

pub fn build_known_whisper_config(provider: &str) -> Option<WhisperCompatConfig> {
    let (endpoint, model, extra): (&str, &str, &[(&str, &str)]) = match provider {
        "glm-asr" => (
            "https://open.bigmodel.cn/api/paas/v4/audio/transcriptions",
            "glm-asr-2512",
            &[("stream", "false")],
        ),
        "openai-whisper" => (
            "https://api.openai.com/v1/audio/transcriptions",
            "whisper-1",
            &[],
        ),
        "groq-whisper" => (
            "https://api.groq.com/openai/v1/audio/transcriptions",
            "whisper-large-v3-turbo",
            &[],
        ),
        "siliconflow" => (
            "https://api.siliconflow.cn/v1/audio/transcriptions",
            "FunAudioLLM/SenseVoiceSmall",
            &[],
        ),
        _ => return None,
    };

    Some(WhisperCompatConfig {
        provider_name: provider.to_string(),
        endpoint: endpoint.to_string(),
        model: model.to_string(),
        extra_fields: extra
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect(),
        api_key_required: true,
    })
}

pub fn stt_provider_requires_api_key(provider: &str) -> bool {
    !matches!(provider, CUSTOM_WHISPER_PROVIDER | APPLE_SPEECH_PROVIDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_local_whisper_url() {
        assert_eq!(
            normalize_custom_whisper_endpoint("http://localhost:8000/v1").unwrap(),
            "http://localhost:8000/v1/audio/transcriptions"
        );
        assert_eq!(
            normalize_custom_whisper_endpoint("http://127.0.0.1:8080/v1/audio/transcriptions/")
                .unwrap(),
            "http://127.0.0.1:8080/v1/audio/transcriptions"
        );
    }

    #[test]
    fn local_providers_do_not_require_api_keys() {
        assert!(!stt_provider_requires_api_key("apple-speech"));
        assert!(!stt_provider_requires_api_key("custom-whisper"));
        assert!(stt_provider_requires_api_key("openai-whisper"));
    }

    #[test]
    fn normalizes_stt_and_whisper_languages() {
        assert_eq!(normalize_stt_language(None), None);
        assert_eq!(normalize_stt_language(Some("")), None);
        assert_eq!(normalize_stt_language(Some("   ")), None);
        assert_eq!(normalize_stt_language(Some("auto")), None);
        assert_eq!(normalize_stt_language(Some("AUTO")), None);
        assert_eq!(normalize_stt_language(Some("multi")), None);
        assert_eq!(normalize_stt_language(Some(" ko ")), Some("ko".into()));

        assert_eq!(normalize_whisper_language(Some("auto")), None);
        assert_eq!(normalize_whisper_language(Some("multi")), None);
        assert_eq!(normalize_whisper_language(Some("KO")), Some("ko".into()));
        assert_eq!(normalize_whisper_language(Some("ko-KR")), Some("ko".into()));
        assert_eq!(
            normalize_whisper_language(Some("zh-Hans")),
            Some("zh".into())
        );
        assert_eq!(normalize_whisper_language(Some("en_US")), Some("en".into()));
    }

    #[test]
    fn stt_language_presets_are_unique_and_iso639_1() {
        use std::collections::HashSet;

        assert_eq!(STT_LANGUAGE_PRESETS[0].code, "");
        let mut seen = HashSet::new();
        for preset in &STT_LANGUAGE_PRESETS[1..] {
            assert_eq!(
                preset.code.len(),
                2,
                "Expected ISO-639-1 code for {}",
                preset.english_label
            );
            assert!(
                preset.code.bytes().all(|b| b.is_ascii_lowercase()),
                "Expected lowercase ASCII code for {}",
                preset.english_label
            );
            assert!(!preset.native_label.is_empty());
            assert!(!preset.english_label.is_empty());
            assert!(seen.insert(preset.code), "Duplicate code: {}", preset.code);
        }
    }
}

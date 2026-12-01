pub mod apple_speech;
pub mod byok;
pub mod config;
pub mod whisper_compat;

use crate::error::AppError;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use whisper_compat::WhisperCompatProvider;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SttConfig {
    pub api_key: String,
    pub language: Option<String>,
    pub smart_format: bool,
    pub sample_rate: u32,
}

impl Default for SttConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            language: None,
            smart_format: true,
            sample_rate: 16_000,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TranscriptEvent {
    Partial { text: String },
    Final { text: String, confidence: f32 },
}

#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn connect(&mut self, config: &SttConfig) -> Result<(), AppError>;
    async fn send_audio(&mut self, chunk: &[u8]) -> Result<(), AppError>;
    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>, AppError>;
    async fn disconnect(&mut self) -> Result<Option<String>, AppError>;
    fn name(&self) -> &str;
}

pub fn create_provider(
    provider_name: &str,
    custom_base_url: Option<&str>,
    custom_model: Option<&str>,
    client: reqwest::Client,
) -> Result<Box<dyn SttProvider>, AppError> {
    match provider_name {
        config::APPLE_SPEECH_PROVIDER => Ok(Box::new(apple_speech::AppleSpeechProvider::new())),
        config::CUSTOM_WHISPER_PROVIDER => {
            let base = custom_base_url.unwrap_or("");
            let model = custom_model.unwrap_or("");
            let wc = config::build_custom_whisper_config(base, model)?;
            Ok(Box::new(WhisperCompatProvider::new(wc, client)))
        }
        "deepgram" => Ok(Box::new(byok::DeepgramProvider::new(client))),
        "assemblyai" => Ok(Box::new(byok::AssemblyAiProvider::new(client))),
        name => {
            let wc = config::build_known_whisper_config(name)
                .ok_or_else(|| AppError::Config(format!("Unknown STT provider: {name}")))?;
            Ok(Box::new(WhisperCompatProvider::new(wc, client)))
        }
    }
}

pub async fn test_stt_connection(
    provider_name: &str,
    custom_base_url: &str,
    custom_model: &str,
    api_key: &str,
    language: Option<&str>,
    client: reqwest::Client,
) -> Result<String, AppError> {
    match provider_name {
        config::APPLE_SPEECH_PROVIDER => {
            let avail = apple_speech::check_apple_speech_availability(language);
            if avail.ready {
                Ok(format!(
                    "Apple Speech ready ({})",
                    avail.locale.unwrap_or_else(|| "default".into())
                ))
            } else {
                Err(AppError::Stt(
                    avail
                        .issue_message
                        .unwrap_or_else(|| "Apple Speech not ready".into()),
                ))
            }
        }
        config::CUSTOM_WHISPER_PROVIDER => {
            let wc = config::build_custom_whisper_config(custom_base_url, custom_model)?;
            let models_url = wc.endpoint.replace("/audio/transcriptions", "/models");
            let mut req = client.get(&models_url);
            if !api_key.trim().is_empty() {
                req = req.bearer_auth(api_key.trim());
            }
            let resp = req
                .send()
                .await
                .map_err(|e| AppError::Stt(format!("Cannot reach {models_url}: {e}")))?;
            if resp.status().is_success() || resp.status().as_u16() == 404 {
                let lang_note =
                    config::normalize_whisper_language(language).unwrap_or_else(|| "auto".into());
                Ok(format!(
                    "Reachable: {} (HTTP {}, lang: {})",
                    wc.endpoint,
                    resp.status(),
                    lang_note
                ))
            } else {
                Err(AppError::Stt(format!(
                    "Endpoint returned HTTP {}",
                    resp.status()
                )))
            }
        }
        other => {
            if config::stt_provider_requires_api_key(other) && api_key.trim().is_empty() {
                return Err(AppError::Stt("API key is required".into()));
            }
            let lang_note = if config::build_known_whisper_config(other).is_some() {
                config::normalize_whisper_language(language)
            } else {
                config::normalize_stt_language(language)
            }
            .unwrap_or_else(|| "auto".into());
            Ok(format!(
                "Configured {other} with API key (lang: {lang_note})"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::STT_PRESETS;

    #[test]
    fn every_stt_preset_creates_provider() {
        let client = reqwest::Client::new();
        for preset in STT_PRESETS {
            let provider = create_provider(
                preset.id,
                Some("http://localhost:8000/v1"),
                Some("whisper-1"),
                client.clone(),
            );
            assert!(
                provider.is_ok(),
                "Failed to create provider for {}",
                preset.id
            );
        }
    }
}

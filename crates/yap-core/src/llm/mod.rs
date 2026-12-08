pub mod openai;
pub mod prompt;

use crate::app_detector::ContextProfile;
use crate::config::PersonalizationConfig;
use crate::error::AppError;
use crate::voice_intent::VoiceIntent;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConfig {
    pub provider: String,
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub max_tokens: u32,
    pub temperature: f64,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "ollama".to_string(),
            api_key: String::new(),
            model: "qwen2.5:7b".to_string(),
            base_url: "http://localhost:11434/v1".to_string(),
            max_tokens: 4096,
            temperature: 0.3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolishRequest {
    pub raw_text: String,
    pub context: ContextProfile,
    pub dictionary: Vec<String>,
    pub personalization: PersonalizationConfig,
    pub mapped_custom_scene_id: Option<String>,
    pub target_lang: String,
    pub selected_text: Option<String>,
    pub voice_intent: VoiceIntent,
}

#[derive(Debug, Clone)]
pub struct AskRequest {
    pub question: String,
    pub selected_text: Option<String>,
    pub personalization: PersonalizationConfig,
}

use std::sync::Arc;

pub const LLM_USER_AGENT: &str = concat!("Yap/", env!("CARGO_PKG_VERSION"));

pub type ChunkCallback = Arc<dyn Fn(&str) + Send + Sync>;

#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn polish(&self, config: &LlmConfig, req: &PolishRequest) -> Result<String, AppError>;
    async fn ask_stream(
        &self,
        config: &LlmConfig,
        req: &AskRequest,
        on_chunk: ChunkCallback,
    ) -> Result<String, AppError>;
}

pub fn is_localhost_url(base_url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(base_url.trim()) else {
        return false;
    };
    matches!(
        parsed.host_str(),
        Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
    )
}

pub fn provider_requires_api_key(provider: &str, base_url: &str) -> bool {
    let p = provider.trim().to_ascii_lowercase();
    !(matches!(p.as_str(), "ollama" | "local-openai") || is_localhost_url(base_url))
}

pub fn create_provider(client: reqwest::Client) -> Box<dyn LlmProvider> {
    Box::new(openai::OpenAiCompatProvider::new(client))
}

pub async fn test_llm_connection(
    config: &LlmConfig,
    client: reqwest::Client,
) -> Result<String, AppError> {
    if provider_requires_api_key(&config.provider, &config.base_url)
        && config.api_key.trim().is_empty()
    {
        return Err(AppError::Llm(format!(
            "API key is required for {}",
            config.provider
        )));
    }
    let provider = create_provider(client);
    let req = AskRequest {
        question: "Reply with OK.".to_string(),
        selected_text: None,
        personalization: PersonalizationConfig::default(),
    };
    let mut reply = String::new();
    let res = provider
        .ask_stream(config, &req, Arc::new(|_chunk| {}))
        .await?;
    reply.push_str(res.trim());
    Ok(format!(
        "Connected to {} ({})",
        config.model,
        if reply.is_empty() { "OK" } else { &reply }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollama_and_localhost_are_keyless() {
        assert!(!provider_requires_api_key(
            "ollama",
            "http://localhost:11434/v1"
        ));
        assert!(!provider_requires_api_key(
            "local-openai",
            "http://127.0.0.1:1234/v1"
        ));
        assert!(!provider_requires_api_key(
            "openai",
            "http://localhost:8080/v1"
        ));
        assert!(provider_requires_api_key(
            "openai",
            "https://api.openai.com/v1"
        ));
    }
}

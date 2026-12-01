use super::prompt::{build_ask_prompts, build_polish_prompts};
use super::{
    provider_requires_api_key, AskRequest, ChunkCallback, LlmConfig, LlmProvider, PolishRequest,
};
use crate::error::AppError;
use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::json;

pub struct OpenAiCompatProvider {
    client: reqwest::Client,
}

impl OpenAiCompatProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    fn is_anthropic(&self, config: &LlmConfig) -> bool {
        config.provider.trim().eq_ignore_ascii_case("claude")
            || config.base_url.contains("api.anthropic.com")
    }

    fn chat_endpoint(base_url: &str) -> String {
        let trimmed = base_url.trim().trim_end_matches('/');
        if trimmed.ends_with("/chat/completions") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/chat/completions")
        }
    }

    async fn complete_non_streaming(
        &self,
        config: &LlmConfig,
        system: &str,
        user: &str,
    ) -> Result<String, AppError> {
        if provider_requires_api_key(&config.provider, &config.base_url)
            && config.api_key.trim().is_empty()
        {
            return Err(AppError::Llm(format!(
                "API key is required for {}",
                config.provider
            )));
        }

        if self.is_anthropic(config) {
            return self.complete_anthropic(config, system, user).await;
        }

        let endpoint = Self::chat_endpoint(&config.base_url);
        let body = json!({
            "model": config.model,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": user }
            ],
            "temperature": config.temperature,
            "max_tokens": config.max_tokens,
            "stream": false
        });

        let mut req = self.client.post(&endpoint).json(&body);
        if !config.api_key.trim().is_empty() {
            req = req.bearer_auth(config.api_key.trim());
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Llm(format!("LLM request failed: {e}")))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Llm(format!("Failed to read LLM response: {e}")))?;
        if !status.is_success() {
            return Err(AppError::Llm(format!("LLM returned {status}: {text}")));
        }

        let val: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| AppError::Llm(format!("Invalid LLM JSON: {e}")))?;
        let content = val["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        Ok(content)
    }

    async fn complete_anthropic(
        &self,
        config: &LlmConfig,
        system: &str,
        user: &str,
    ) -> Result<String, AppError> {
        let base = config.base_url.trim().trim_end_matches('/');
        let endpoint = if base.ends_with("/messages") {
            base.to_string()
        } else {
            format!("{base}/messages")
        };
        let body = json!({
            "model": config.model,
            "system": system,
            "messages": [{ "role": "user", "content": user }],
            "temperature": config.temperature,
            "max_tokens": config.max_tokens
        });
        let resp = self
            .client
            .post(&endpoint)
            .header("x-api-key", config.api_key.trim())
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Llm(format!("Anthropic request failed: {e}")))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Llm(format!("Anthropic read failed: {e}")))?;
        if !status.is_success() {
            return Err(AppError::Llm(format!(
                "Anthropic returned {status}: {text}"
            )));
        }
        let val: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| AppError::Llm(format!("Anthropic JSON error: {e}")))?;
        let content = val["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        Ok(content)
    }

    async fn stream_openai_compat(
        &self,
        config: &LlmConfig,
        system: &str,
        user: &str,
        on_chunk: ChunkCallback,
    ) -> Result<String, AppError> {
        if self.is_anthropic(config) {
            let full = self.complete_anthropic(config, system, user).await?;
            on_chunk(&full);
            return Ok(full);
        }

        let endpoint = Self::chat_endpoint(&config.base_url);
        let body = json!({
            "model": config.model,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": user }
            ],
            "temperature": config.temperature,
            "max_tokens": config.max_tokens,
            "stream": true
        });

        let mut req = self.client.post(&endpoint).json(&body);
        if !config.api_key.trim().is_empty() {
            req = req.bearer_auth(config.api_key.trim());
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Llm(format!("LLM stream failed: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(AppError::Llm(format!("LLM returned {status}: {err_body}")));
        }

        let mut stream = resp.bytes_stream();
        let mut line_buf = String::new();
        let mut full = String::new();

        while let Some(item) = stream.next().await {
            let bytes = item.map_err(|e| AppError::Llm(format!("Stream read error: {e}")))?;
            line_buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(pos) = line_buf.find('\n') {
                let line = line_buf[..pos].trim().to_string();
                line_buf.drain(..=pos);
                if let Some(data) = line.strip_prefix("data:") {
                    let data = data.trim();
                    if data == "[DONE]" {
                        continue;
                    }
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(delta) = val["choices"][0]["delta"]["content"].as_str() {
                            if !delta.is_empty() {
                                full.push_str(delta);
                                on_chunk(delta);
                            }
                        }
                    }
                }
            }
        }
        Ok(full.trim().to_string())
    }
}

#[async_trait]
impl LlmProvider for OpenAiCompatProvider {
    async fn polish(&self, config: &LlmConfig, req: &PolishRequest) -> Result<String, AppError> {
        let (sys, user) = build_polish_prompts(req);
        self.complete_non_streaming(config, &sys, &user).await
    }

    async fn ask_stream(
        &self,
        config: &LlmConfig,
        req: &AskRequest,
        on_chunk: ChunkCallback,
    ) -> Result<String, AppError> {
        if provider_requires_api_key(&config.provider, &config.base_url)
            && config.api_key.trim().is_empty()
        {
            return Err(AppError::Llm(format!(
                "API key is required for {}",
                config.provider
            )));
        }
        let (sys, user) = build_ask_prompts(req);
        self.stream_openai_compat(config, &sys, &user, on_chunk)
            .await
    }
}

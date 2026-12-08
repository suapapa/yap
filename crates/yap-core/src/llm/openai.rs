use super::prompt::{build_ask_prompts, build_polish_prompts};
use super::{
    provider_requires_api_key, AskRequest, ChunkCallback, LlmConfig, LlmProvider, PolishRequest,
    LLM_USER_AGENT,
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

    fn is_openrouter(&self, config: &LlmConfig) -> bool {
        config.provider.trim().eq_ignore_ascii_case("openrouter")
            || config.base_url.contains("openrouter.ai")
    }

    fn with_client_headers(
        &self,
        config: &LlmConfig,
        req: reqwest::RequestBuilder,
    ) -> reqwest::RequestBuilder {
        let req = req.header(reqwest::header::USER_AGENT, LLM_USER_AGENT);
        if self.is_openrouter(config) {
            req.header("X-Title", LLM_USER_AGENT)
        } else {
            req
        }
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

        let mut req = self.with_client_headers(config, self.client.post(&endpoint).json(&body));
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
            .with_client_headers(
                config,
                self.client
                    .post(&endpoint)
                    .header("x-api-key", config.api_key.trim())
                    .header("anthropic-version", "2023-06-01")
                    .json(&body),
            )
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

        let mut req = self.with_client_headers(config, self.client.post(&endpoint).json(&body));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_detector::ContextProfile;
    use crate::config::PersonalizationConfig;
    use crate::events::VoiceMode;
    use crate::voice_intent::VoiceIntent;
    use std::collections::HashMap;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_llm_server(
        content_type: &'static str,
        response_body: &'static str,
    ) -> (String, tokio::sync::oneshot::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();

        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut raw = Vec::new();
            let mut buf = [0u8; 4096];
            let mut content_length: Option<usize> = None;
            let mut header_end: Option<usize> = None;

            loop {
                let n = socket.read(&mut buf).await.unwrap();
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
                if header_end.is_none() {
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&raw[..pos]);
                        for line in headers.lines() {
                            if let Some((name, val)) = line.split_once(':') {
                                if name.eq_ignore_ascii_case("content-length") {
                                    content_length = val.trim().parse().ok();
                                }
                            }
                        }
                    }
                }
                if let (Some(end), Some(len)) = (header_end, content_length) {
                    if raw.len() >= end + len {
                        break;
                    }
                }
            }

            let captured = String::from_utf8_lossy(&raw).into_owned();
            let _ = tx.send(captured);

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response_body.len(),
                response_body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        });

        (format!("http://{addr}/v1"), rx)
    }

    fn parse_request_headers(raw: &str) -> HashMap<String, String> {
        let head = raw.split("\r\n\r\n").next().unwrap_or("");
        head.lines()
            .skip(1)
            .filter_map(|line| {
                let (name, val) = line.split_once(':')?;
                Some((name.trim().to_ascii_lowercase(), val.trim().to_string()))
            })
            .collect()
    }

    fn sample_polish_request() -> PolishRequest {
        PolishRequest {
            raw_text: "hello world".into(),
            context: ContextProfile::default(),
            dictionary: Vec::new(),
            personalization: PersonalizationConfig::default(),
            mapped_custom_scene_id: None,
            target_lang: "en".into(),
            selected_text: None,
            voice_intent: VoiceIntent::resolve(VoiceMode::Dictation, false, false, "en"),
        }
    }

    #[tokio::test]
    async fn polish_sends_yap_user_agent_header() {
        let (base_url, rx) = spawn_mock_llm_server(
            "application/json",
            r#"{"choices":[{"message":{"content":"Hello, world."}}]}"#,
        )
        .await;
        let provider = OpenAiCompatProvider::new(reqwest::Client::new());
        let cfg = LlmConfig {
            provider: "openai".into(),
            api_key: String::new(),
            model: "gpt-4o-mini".into(),
            base_url,
            max_tokens: 128,
            temperature: 0.2,
        };
        let out = provider
            .polish(&cfg, &sample_polish_request())
            .await
            .unwrap();
        assert_eq!(out, "Hello, world.");
        let headers = parse_request_headers(&rx.await.unwrap());
        assert_eq!(
            headers.get("user-agent").map(String::as_str),
            Some(LLM_USER_AGENT)
        );
        assert!(!headers.contains_key("x-title"));
    }

    #[tokio::test]
    async fn ask_stream_sends_yap_user_agent_header() {
        let (base_url, rx) = spawn_mock_llm_server(
            "text/event-stream",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hi \"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"there\"}}]}\n\ndata: [DONE]\n\n",
        )
        .await;
        let provider = OpenAiCompatProvider::new(reqwest::Client::new());
        let cfg = LlmConfig {
            provider: "openai".into(),
            api_key: String::new(),
            model: "gpt-4o-mini".into(),
            base_url,
            max_tokens: 128,
            temperature: 0.2,
        };
        let req = AskRequest {
            question: "Hello?".into(),
            selected_text: None,
            personalization: PersonalizationConfig::default(),
        };
        let out = provider
            .ask_stream(&cfg, &req, Arc::new(|_| {}))
            .await
            .unwrap();
        assert_eq!(out, "Hi there");
        let headers = parse_request_headers(&rx.await.unwrap());
        assert_eq!(
            headers.get("user-agent").map(String::as_str),
            Some(LLM_USER_AGENT)
        );
    }

    #[tokio::test]
    async fn anthropic_sends_yap_user_agent_header() {
        let (base_url, rx) =
            spawn_mock_llm_server("application/json", r#"{"content":[{"text":"Polished."}]}"#)
                .await;
        let provider = OpenAiCompatProvider::new(reqwest::Client::new());
        let cfg = LlmConfig {
            provider: "claude".into(),
            api_key: "test-anthropic-key".into(),
            model: "claude-3-5-haiku-latest".into(),
            base_url,
            max_tokens: 128,
            temperature: 0.2,
        };
        let out = provider
            .polish(&cfg, &sample_polish_request())
            .await
            .unwrap();
        assert_eq!(out, "Polished.");
        let headers = parse_request_headers(&rx.await.unwrap());
        assert_eq!(
            headers.get("user-agent").map(String::as_str),
            Some(LLM_USER_AGENT)
        );
        assert_eq!(
            headers.get("x-api-key").map(String::as_str),
            Some("test-anthropic-key")
        );
        assert_eq!(
            headers.get("anthropic-version").map(String::as_str),
            Some("2023-06-01")
        );
    }

    #[tokio::test]
    async fn openrouter_sends_user_agent_and_x_title_headers() {
        let (base_url, rx) = spawn_mock_llm_server(
            "application/json",
            r#"{"choices":[{"message":{"content":"Routed."}}]}"#,
        )
        .await;
        let provider = OpenAiCompatProvider::new(reqwest::Client::new());
        let cfg = LlmConfig {
            provider: "openrouter".into(),
            api_key: String::new(),
            model: "openai/gpt-4o-mini".into(),
            base_url,
            max_tokens: 128,
            temperature: 0.2,
        };
        let out = provider
            .polish(&cfg, &sample_polish_request())
            .await
            .unwrap();
        assert_eq!(out, "Routed.");
        let headers = parse_request_headers(&rx.await.unwrap());
        assert_eq!(
            headers.get("user-agent").map(String::as_str),
            Some(LLM_USER_AGENT)
        );
        assert_eq!(
            headers.get("x-title").map(String::as_str),
            Some(LLM_USER_AGENT)
        );
    }
}

use super::config::{normalize_whisper_language, WhisperCompatConfig};
use super::{SttConfig, SttProvider, TranscriptEvent};
use crate::audio::encode_wav_pcm16;
use crate::error::AppError;
use async_trait::async_trait;
use reqwest::multipart::{Form, Part};

pub struct WhisperCompatProvider {
    cfg: WhisperCompatConfig,
    client: reqwest::Client,
    config: SttConfig,
    pcm_samples: Vec<i16>,
}

impl WhisperCompatProvider {
    pub fn new(cfg: WhisperCompatConfig, client: reqwest::Client) -> Self {
        Self {
            cfg,
            client,
            config: SttConfig::default(),
            pcm_samples: Vec::new(),
        }
    }
}

#[async_trait]
impl SttProvider for WhisperCompatProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<(), AppError> {
        if self.cfg.api_key_required && config.api_key.trim().is_empty() {
            return Err(AppError::Stt(format!(
                "API key is required for {}",
                self.cfg.provider_name
            )));
        }
        self.config = config.clone();
        self.pcm_samples.clear();
        Ok(())
    }

    async fn send_audio(&mut self, chunk: &[u8]) -> Result<(), AppError> {
        for &pair in chunk.as_chunks::<2>().0 {
            self.pcm_samples.push(i16::from_le_bytes(pair));
        }
        Ok(())
    }

    async fn recv_transcript(&mut self) -> Result<Option<TranscriptEvent>, AppError> {
        Ok(None)
    }

    async fn disconnect(&mut self) -> Result<Option<String>, AppError> {
        if self.pcm_samples.is_empty() {
            return Ok(Some(String::new()));
        }
        let wav = encode_wav_pcm16(&self.pcm_samples, self.config.sample_rate.max(16000));
        let file_part = Part::bytes(wav)
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .map_err(|e| AppError::Stt(e.to_string()))?;

        let mut form = Form::new()
            .part("file", file_part)
            .text("model", self.cfg.model.clone());

        if let Some(lang) = normalize_whisper_language(self.config.language.as_deref()) {
            form = form.text("language", lang);
        }

        for (k, v) in &self.cfg.extra_fields {
            form = form.text(k.clone(), v.clone());
        }

        let mut req = self.client.post(&self.cfg.endpoint).multipart(form);
        let key = self.config.api_key.trim();
        if !key.is_empty() {
            req = req.bearer_auth(key);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Stt(format!("Whisper request failed: {e}")))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Stt(format!("Failed to read Whisper response: {e}")))?;

        if !status.is_success() {
            return Err(AppError::Stt(format!(
                "Whisper endpoint returned {status}: {body}"
            )));
        }

        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) {
            if let Some(text) = json.get("text").and_then(|v| v.as_str()) {
                return Ok(Some(text.trim().to_string()));
            }
        }
        Ok(Some(body.trim().to_string()))
    }

    fn name(&self) -> &str {
        &self.cfg.provider_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_whisper_server() -> (String, tokio::sync::oneshot::Receiver<String>) {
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

            let body = r#"{"text":"안녕하세요"}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = socket.write_all(resp.as_bytes()).await;
        });

        (format!("http://{addr}/v1/audio/transcriptions"), rx)
    }

    async fn run_whisper_request(language: Option<&str>) -> (Option<String>, String) {
        let (endpoint, body_rx) = spawn_mock_whisper_server().await;
        let mut provider = WhisperCompatProvider::new(
            WhisperCompatConfig {
                provider_name: "custom-whisper".into(),
                endpoint,
                model: "whisper-1".into(),
                extra_fields: Vec::new(),
                api_key_required: false,
            },
            reqwest::Client::new(),
        );
        provider
            .connect(&SttConfig {
                api_key: String::new(),
                language: language.map(str::to_string),
                smart_format: true,
                sample_rate: 16_000,
            })
            .await
            .unwrap();
        provider.send_audio(&[0u8, 1u8, 2u8, 3u8]).await.unwrap();
        let transcript = provider.disconnect().await.unwrap();
        let captured = body_rx.await.unwrap();
        (transcript, captured)
    }

    #[tokio::test]
    async fn sends_normalized_iso639_1_language_field() {
        let (transcript, captured) = run_whisper_request(Some("ko-KR")).await;
        assert_eq!(transcript.as_deref(), Some("안녕하세요"));
        assert!(captured.contains("name=\"model\"\r\n\r\nwhisper-1"));
        assert!(captured.contains("name=\"language\"\r\n\r\nko\r\n"));
    }

    #[tokio::test]
    async fn omits_language_field_when_auto_or_unset() {
        for lang in [None, Some("auto"), Some("multi"), Some("   ")] {
            let (transcript, captured) = run_whisper_request(lang).await;
            assert_eq!(transcript.as_deref(), Some("안녕하세요"));
            assert!(
                !captured.contains("name=\"language\""),
                "Expected no language field for {lang:?}"
            );
        }
    }
}

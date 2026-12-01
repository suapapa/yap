use super::config::normalize_stt_language;
use super::{SttConfig, SttProvider, TranscriptEvent};
use crate::audio::encode_wav_pcm16;
use crate::error::AppError;
use async_trait::async_trait;

pub struct DeepgramProvider {
    client: reqwest::Client,
    config: SttConfig,
    pcm_samples: Vec<i16>,
}

impl DeepgramProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            config: SttConfig::default(),
            pcm_samples: Vec::new(),
        }
    }
}

#[async_trait]
impl SttProvider for DeepgramProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<(), AppError> {
        if config.api_key.trim().is_empty() {
            return Err(AppError::Stt("Deepgram API key is required".into()));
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
        let mut url = url::Url::parse("https://api.deepgram.com/v1/listen")
            .map_err(|e| AppError::Stt(e.to_string()))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("model", "nova-3");
            q.append_pair(
                "smart_format",
                if self.config.smart_format {
                    "true"
                } else {
                    "false"
                },
            );
            if let Some(lang) = normalize_stt_language(self.config.language.as_deref()) {
                q.append_pair("language", &lang);
            } else {
                q.append_pair("detect_language", "true");
            }
        }
        let resp = self
            .client
            .post(url)
            .header(
                "Authorization",
                format!("Token {}", self.config.api_key.trim()),
            )
            .header("Content-Type", "audio/wav")
            .body(wav)
            .send()
            .await
            .map_err(|e| AppError::Stt(format!("Deepgram request failed: {e}")))?;

        let status = resp.status();
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Stt(format!("Deepgram response error: {e}")))?;
        if !status.is_success() {
            return Err(AppError::Stt(format!("Deepgram {status}: {body}")));
        }
        let transcript = body["results"]["channels"][0]["alternatives"][0]["transcript"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        Ok(Some(transcript))
    }

    fn name(&self) -> &str {
        "Deepgram Nova-3"
    }
}

pub struct AssemblyAiProvider {
    client: reqwest::Client,
    config: SttConfig,
    pcm_samples: Vec<i16>,
}

impl AssemblyAiProvider {
    pub fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            config: SttConfig::default(),
            pcm_samples: Vec::new(),
        }
    }
}

#[async_trait]
impl SttProvider for AssemblyAiProvider {
    async fn connect(&mut self, config: &SttConfig) -> Result<(), AppError> {
        if config.api_key.trim().is_empty() {
            return Err(AppError::Stt("AssemblyAI API key is required".into()));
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
        let key = self.config.api_key.trim();

        let upload_resp = self
            .client
            .post("https://api.assemblyai.com/v2/upload")
            .header("Authorization", key)
            .body(wav)
            .send()
            .await
            .map_err(|e| AppError::Stt(format!("AssemblyAI upload failed: {e}")))?;
        let upload_json: serde_json::Value = upload_resp
            .json()
            .await
            .map_err(|e| AppError::Stt(format!("AssemblyAI upload parse error: {e}")))?;
        let audio_url = upload_json["upload_url"]
            .as_str()
            .ok_or_else(|| AppError::Stt("AssemblyAI missing upload_url".into()))?;

        let mut req_body = serde_json::json!({ "audio_url": audio_url });
        if let Some(lang) = normalize_stt_language(self.config.language.as_deref()) {
            req_body["language_code"] = serde_json::Value::String(lang);
        } else {
            req_body["language_detection"] = serde_json::Value::Bool(true);
        }

        let create_resp = self
            .client
            .post("https://api.assemblyai.com/v2/transcript")
            .header("Authorization", key)
            .json(&req_body)
            .send()
            .await
            .map_err(|e| AppError::Stt(format!("AssemblyAI create failed: {e}")))?;
        let create_json: serde_json::Value = create_resp
            .json()
            .await
            .map_err(|e| AppError::Stt(format!("AssemblyAI create parse error: {e}")))?;
        let id = create_json["id"]
            .as_str()
            .ok_or_else(|| AppError::Stt("AssemblyAI missing transcript id".into()))?;

        let poll_url = format!("https://api.assemblyai.com/v2/transcript/{id}");
        for _ in 0..60 {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            let poll_resp = self
                .client
                .get(&poll_url)
                .header("Authorization", key)
                .send()
                .await
                .map_err(|e| AppError::Stt(format!("AssemblyAI poll failed: {e}")))?;
            let poll_json: serde_json::Value = poll_resp
                .json()
                .await
                .map_err(|e| AppError::Stt(format!("AssemblyAI poll parse error: {e}")))?;
            match poll_json["status"].as_str() {
                Some("completed") => {
                    return Ok(Some(
                        poll_json["text"].as_str().unwrap_or("").trim().to_string(),
                    ));
                }
                Some("error") => {
                    return Err(AppError::Stt(
                        poll_json["error"]
                            .as_str()
                            .unwrap_or("AssemblyAI transcription error")
                            .to_string(),
                    ));
                }
                _ => {}
            }
        }
        Err(AppError::Stt("AssemblyAI transcription timed out".into()))
    }

    fn name(&self) -> &str {
        "AssemblyAI"
    }
}

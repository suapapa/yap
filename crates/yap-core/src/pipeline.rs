use crate::app_detector::{detect_frontmost_context, ContextProfile};
use crate::audio::{encode_wav_pcm16, pcm16_to_le_bytes, AudioCaptureHandle, TARGET_SAMPLE_RATE};
use crate::config::{AppConfig, PolishStyle};
use crate::credentials::CredentialStore;
use crate::dictionary_io::apply_correction_rules;
use crate::error::AppError;
use crate::events::{CapsuleAlert, CoreEvent, PipelineState, VoiceMode};
use crate::llm::{self, AskRequest, LlmConfig, PolishRequest};
use crate::output::deliver_text;
use crate::selection::capture_selected_text;
use crate::storage::Database;
use crate::stt::{self, SttConfig, SttProvider};
use crate::voice_intent::VoiceIntent;
use async_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use yap_scenes::waveform::waveform_level;

struct ActiveSession {
    mode: VoiceMode,
    started_at: Instant,
    context: ContextProfile,
    selected_text: Option<String>,
    capture: Option<AudioCaptureHandle>,
    stt_provider: Box<dyn SttProvider>,
    pcm_samples: Arc<Mutex<Vec<i16>>>,
}

pub struct Pipeline {
    state: Mutex<PipelineState>,
    cancel_before_record: AtomicBool,
    session: tokio::sync::Mutex<Option<ActiveSession>>,
    events: Sender<CoreEvent>,
    http_client: reqwest::Client,
}

impl Pipeline {
    pub fn new(events: Sender<CoreEvent>, http_client: reqwest::Client) -> Self {
        Self {
            state: Mutex::new(PipelineState::Idle),
            cancel_before_record: AtomicBool::new(false),
            session: tokio::sync::Mutex::new(None),
            events,
            http_client,
        }
    }

    pub fn request_stop_while_preparing(&self) {
        self.cancel_before_record.store(true, Ordering::SeqCst);
    }

    pub fn current_state(&self) -> PipelineState {
        self.state.lock().map(|g| *g).unwrap_or(PipelineState::Idle)
    }

    fn set_state(&self, state: PipelineState, mode: VoiceMode) {
        if let Ok(mut g) = self.state.lock() {
            *g = state;
        }
        let _ = self
            .events
            .try_send(CoreEvent::PipelineStateChanged { state, mode });
    }

    fn emit_alert(&self, message: impl Into<String>, is_error: bool) {
        let _ = self.events.try_send(CoreEvent::CapsuleAlert(CapsuleAlert {
            message: message.into(),
            is_error,
        }));
    }

    pub async fn start_recording(
        &self,
        mode: VoiceMode,
        config: &AppConfig,
        db: &Database,
        creds: &CredentialStore,
    ) -> Result<(), AppError> {
        let mut session_guard = self.session.lock().await;
        if session_guard.is_some() {
            return Err(AppError::Audio("Recording is already in progress".into()));
        }

        self.cancel_before_record.store(false, Ordering::SeqCst);
        self.set_state(PipelineState::Preparing, mode);

        let mappings = db.list_app_mappings().unwrap_or_default();
        let context = detect_frontmost_context(&mappings);
        let selected_text = if config.selected_text_context_enabled {
            tokio::task::spawn_blocking(capture_selected_text)
                .await
                .ok()
                .flatten()
        } else {
            None
        };

        if self.cancel_before_record.swap(false, Ordering::SeqCst) {
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        let mut provider = match stt::create_provider(
            &config.stt_provider,
            Some(&config.custom_whisper_base_url),
            Some(&config.custom_whisper_model),
            self.http_client.clone(),
        ) {
            Ok(p) => p,
            Err(err) => {
                self.set_state(PipelineState::Idle, mode);
                self.emit_alert(err.to_string(), true);
                return Err(err);
            }
        };

        let api_key = creds.get_stt_key(&config.stt_provider).unwrap_or_default();
        let stt_cfg = SttConfig {
            api_key,
            language: config.stt_language.clone(),
            smart_format: true,
            sample_rate: TARGET_SAMPLE_RATE,
        };
        if let Err(err) = provider.connect(&stt_cfg).await {
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert(err.to_string(), true);
            return Err(err);
        }

        if self.cancel_before_record.swap(false, Ordering::SeqCst) {
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        let pcm_samples = Arc::new(Mutex::new(Vec::<i16>::new()));
        let pcm_clone = Arc::clone(&pcm_samples);
        let events_tx = self.events.clone();

        let capture = match AudioCaptureHandle::start(
            config.microphone_device.as_deref(),
            move |chunk, rms| {
                if let Ok(mut buf) = pcm_clone.lock() {
                    buf.extend_from_slice(chunk);
                }
                let _ = events_tx.try_send(CoreEvent::AudioLevel {
                    rms,
                    level: waveform_level(rms),
                });
            },
        ) {
            Ok(cap) => cap,
            Err(err) => {
                self.set_state(PipelineState::Idle, mode);
                self.emit_alert(err.to_string(), true);
                return Err(err);
            }
        };

        if self.cancel_before_record.swap(false, Ordering::SeqCst) {
            let _ = capture.stop();
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        *session_guard = Some(ActiveSession {
            mode,
            started_at: Instant::now(),
            context,
            selected_text,
            capture: Some(capture),
            stt_provider: provider,
            pcm_samples,
        });
        self.set_state(PipelineState::Recording, mode);
        Ok(())
    }

    pub async fn cancel_recording(&self) {
        let mut session_guard = self.session.lock().await;
        if let Some(mut sess) = session_guard.take() {
            if let Some(cap) = sess.capture.take() {
                let _ = cap.stop();
            }
            self.set_state(PipelineState::Idle, sess.mode);
        }
    }

    pub async fn stop_recording(
        &self,
        config: &RwLock<AppConfig>,
        db: &Database,
        creds: &CredentialStore,
    ) -> Result<(), AppError> {
        let mut session_guard = self.session.lock().await;
        let Some(mut sess) = session_guard.take() else {
            return Ok(());
        };
        drop(session_guard);

        let mode = sess.mode;
        let duration_ms = sess.started_at.elapsed().as_millis() as i64;
        if let Some(cap) = sess.capture.take() {
            let _ = cap.stop();
        }

        let samples = sess
            .pcm_samples
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if samples.is_empty() {
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert("No audio captured", true);
            return Ok(());
        }

        self.set_state(PipelineState::Transcribing, mode);
        let bytes = pcm16_to_le_bytes(&samples);
        if let Err(err) = sess.stt_provider.send_audio(&bytes).await {
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert(err.to_string(), true);
            return Err(err);
        }
        let raw_text = match sess.stt_provider.disconnect().await {
            Ok(text) => text.unwrap_or_default().trim().to_string(),
            Err(err) => {
                self.set_state(PipelineState::Idle, mode);
                self.emit_alert(err.to_string(), true);
                return Err(err);
            }
        };

        let cfg = config.read().map(|g| g.clone()).unwrap_or_default();

        if raw_text.is_empty() {
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert("No speech detected", true);
            return Ok(());
        }

        let rules = db.list_correction_rules().unwrap_or_default();
        let corrected = apply_correction_rules(&raw_text, &rules);
        let dictionary = db.list_dictionary().unwrap_or_default();
        let mappings = db.list_app_mappings().unwrap_or_default();
        let mapped_scene_id = mappings
            .iter()
            .find(|m| m.app_identifier.eq_ignore_ascii_case(&sess.context.id))
            .and_then(|m| m.custom_scene_id.clone());

        let intent = VoiceIntent::resolve(
            mode,
            sess.selected_text.is_some(),
            cfg.translate_enabled,
            &cfg.target_lang,
        );

        let llm_cfg = LlmConfig {
            provider: cfg.llm_provider.clone(),
            api_key: creds.get_llm_key(&cfg.llm_provider).unwrap_or_default(),
            model: cfg.llm_model.clone(),
            base_url: cfg.llm_base_url.clone(),
            max_tokens: cfg.llm_max_tokens,
            temperature: cfg.llm_temperature,
        };

        let wav_bytes = cfg
            .save_recording_audio
            .then(|| encode_wav_pcm16(&samples, TARGET_SAMPLE_RATE));

        if mode == VoiceMode::Ask {
            self.set_state(PipelineState::Polishing, mode);
            let _ = self.events.try_send(CoreEvent::AskStarted {
                question: corrected.clone(),
            });
            let llm_provider = llm::create_provider(self.http_client.clone());
            let events_tx = self.events.clone();
            let ask_req = AskRequest {
                question: corrected.clone(),
                selected_text: sess.selected_text.clone(),
                personalization: cfg.personalization.clone(),
            };
            let answer = match llm_provider
                .ask_stream(
                    &llm_cfg,
                    &ask_req,
                    Arc::new(move |chunk| {
                        let _ = events_tx.try_send(CoreEvent::AskChunk {
                            chunk: chunk.to_string(),
                        });
                    }),
                )
                .await
            {
                Ok(ans) => ans,
                Err(err) => {
                    self.set_state(PipelineState::Idle, mode);
                    self.emit_alert(err.to_string(), true);
                    return Err(err);
                }
            };

            let history_id = if cfg.history_enabled {
                match db.insert_history(
                    &sess.context.label,
                    sess.context.family,
                    &cfg.stt_provider,
                    &corrected,
                    &corrected,
                    cfg.stt_language.as_deref(),
                    duration_ms,
                    VoiceMode::Ask,
                    Some(&answer),
                    "ok",
                    None,
                    wav_bytes.as_deref(),
                ) {
                    Ok(id) => {
                        let _ =
                            db.prune_history(cfg.history_max_entries, cfg.history_retention_days);
                        id
                    }
                    Err(err) => {
                        self.set_state(PipelineState::Idle, mode);
                        self.emit_alert(err.to_string(), true);
                        return Err(err);
                    }
                }
            } else {
                0
            };

            let _ = self.events.try_send(CoreEvent::AskCompleted {
                history_id,
                question: corrected,
                answer,
            });
            let _ = self.events.try_send(CoreEvent::HistoryUpdated);
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        let should_run_llm = (cfg.polish_enabled
            && cfg.personalization.polish_style != PolishStyle::Off)
            || intent.is_translation()
            || sess.selected_text.is_some();

        let final_text = if should_run_llm {
            self.set_state(PipelineState::Polishing, mode);
            let llm_provider = llm::create_provider(self.http_client.clone());
            let polish_req = PolishRequest {
                raw_text: corrected.clone(),
                context: sess.context.clone(),
                dictionary,
                personalization: cfg.personalization.clone(),
                mapped_custom_scene_id: mapped_scene_id,
                target_lang: cfg.target_lang.clone(),
                selected_text: sess.selected_text.clone(),
                voice_intent: intent,
            };
            match llm_provider.polish(&llm_cfg, &polish_req).await {
                Ok(polished) if !polished.trim().is_empty() => polished,
                Ok(_) => corrected.clone(),
                Err(err) => {
                    tracing::warn!("LLM polish failed, falling back to raw transcript: {err}");
                    self.emit_alert(format!("LLM fallback: {err}"), true);
                    corrected.clone()
                }
            }
        } else {
            corrected.clone()
        };

        self.set_state(PipelineState::Outputting, mode);
        let (out_status, out_err) = match deliver_text(&final_text, cfg.output_mode) {
            Ok(status) => (status.to_string(), None),
            Err(err) => ("error".to_string(), Some(err.to_string())),
        };

        let history_id = if cfg.history_enabled {
            match db.insert_history(
                &sess.context.label,
                sess.context.family,
                &cfg.stt_provider,
                &corrected,
                &final_text,
                cfg.stt_language.as_deref(),
                duration_ms,
                mode,
                None,
                &out_status,
                out_err.as_deref(),
                wav_bytes.as_deref(),
            ) {
                Ok(id) => {
                    let _ = db.prune_history(cfg.history_max_entries, cfg.history_retention_days);
                    id
                }
                Err(err) => {
                    self.set_state(PipelineState::Idle, mode);
                    self.emit_alert(err.to_string(), true);
                    return Err(err);
                }
            }
        } else {
            0
        };

        let _ = self.events.try_send(CoreEvent::TranscriptCompleted {
            history_id,
            raw_text: corrected,
            polished_text: final_text,
            mode,
        });
        let _ = self.events.try_send(CoreEvent::HistoryUpdated);
        self.set_state(PipelineState::Idle, mode);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_stop_while_preparing_sets_and_resets_flag() {
        let (tx, _rx) = async_channel::unbounded();
        let pipeline = Pipeline::new(tx, reqwest::Client::new());
        assert!(!pipeline.cancel_before_record.load(Ordering::SeqCst));
        pipeline.request_stop_while_preparing();
        assert!(pipeline.cancel_before_record.swap(false, Ordering::SeqCst));
        assert!(!pipeline.cancel_before_record.load(Ordering::SeqCst));
        assert_eq!(pipeline.current_state(), PipelineState::Idle);
    }
}

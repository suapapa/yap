use crate::app_detector::{detect_frontmost_context, ContextProfile};
use crate::audio::{
    encode_wav_pcm16, pcm16_to_le_bytes, AudioCaptureHandle, AUDIO_ACTIVITY_RMS_THRESHOLD,
    TARGET_SAMPLE_RATE,
};
use crate::config::{AppConfig, PolishStyle};
use crate::credentials::CredentialStore;
use crate::dictionary_io::apply_correction_rules;
use crate::error::{recover_mutex, recover_read, AppError};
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
use yap_scenes::i18n::{I18n, Language};
use yap_scenes::waveform::waveform_level;

struct ActiveSession {
    mode: VoiceMode,
    started_at: Instant,
    context: ContextProfile,
    selected_text: Option<String>,
    capture: Option<AudioCaptureHandle>,
    stt_provider: Box<dyn SttProvider>,
    pcm_samples: Arc<Mutex<Vec<i16>>>,
    heard_audio: Arc<AtomicBool>,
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

    pub fn clear_stop_while_preparing(&self) {
        self.cancel_before_record.store(false, Ordering::SeqCst);
    }

    pub fn current_state(&self) -> PipelineState {
        *recover_mutex(&self.state, "pipeline_state")
    }

    fn set_state(&self, state: PipelineState, mode: VoiceMode) {
        *recover_mutex(&self.state, "pipeline_state") = state;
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

        // Do not clear `cancel_before_record` here — Hold mode may set it between the
        // Pressed spawn and this await if the user already released the key.
        self.set_state(PipelineState::Preparing, mode);

        if self.cancel_before_record.swap(false, Ordering::SeqCst) {
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        let mappings = db.list_app_mappings().unwrap_or_default();
        let context = detect_frontmost_context(&mappings);

        // Start the mic before slow STT connect / network work so Hold-to-talk shows
        // waveform immediately and early-release cancel still captures the abort cleanly.
        let pcm_samples = Arc::new(Mutex::new(Vec::<i16>::new()));
        let pcm_clone = Arc::clone(&pcm_samples);
        let heard_audio = Arc::new(AtomicBool::new(false));
        let heard_clone = Arc::clone(&heard_audio);
        let events_tx = self.events.clone();

        let capture = match AudioCaptureHandle::start(
            config.microphone_device.as_deref(),
            move |chunk, rms| {
                recover_mutex(&pcm_clone, "pcm_samples").extend_from_slice(chunk);
                if rms.is_finite() && rms > AUDIO_ACTIVITY_RMS_THRESHOLD {
                    heard_clone.store(true, Ordering::Relaxed);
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

        let mut provider = match stt::create_provider(
            &config.stt_provider,
            Some(&config.custom_whisper_base_url),
            Some(&config.custom_whisper_model),
            self.http_client.clone(),
        ) {
            Ok(p) => p,
            Err(err) => {
                let _ = capture.stop();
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
            let _ = capture.stop();
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert(err.to_string(), true);
            return Err(err);
        }

        if self.cancel_before_record.swap(false, Ordering::SeqCst) {
            let _ = capture.stop();
            self.set_state(PipelineState::Idle, mode);
            return Ok(());
        }

        *session_guard = Some(ActiveSession {
            mode,
            started_at: Instant::now(),
            context,
            // Selected text is captured on stop so hotkey modifiers are fully released
            // (Cmd+C while Fn is held conflicts with the native tap / target app).
            selected_text: None,
            capture: Some(capture),
            stt_provider: provider,
            pcm_samples,
            heard_audio,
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

        let samples = recover_mutex(&sess.pcm_samples, "pcm_samples").clone();
        let heard_audio = sess.heard_audio.load(Ordering::Relaxed);
        let cfg = recover_read(config, "config").clone();

        // Skip STT when the mic produced no usable energy — silent PCM still hallucinates
        // transcripts on Whisper / cloud STT. Use the per-chunk latch (not whole-buffer RMS)
        // so a brief utterance surrounded by silence is not discarded.
        if samples.is_empty() || !heard_audio {
            self.set_state(PipelineState::Idle, mode);
            // Prefer the short capsule copy so the floating pill stays within its window.
            let msg = I18n::new(Language::from_code(&cfg.ui_language))
                .t("capsule.errors.stt_no_speech_detected");
            self.emit_alert(msg, true);
            return Ok(());
        }

        // Capture after release so synthetic Cmd+C does not race the hotkey modifiers.
        if cfg.selected_text_context_enabled {
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            sess.selected_text = tokio::task::spawn_blocking(capture_selected_text)
                .await
                .ok()
                .flatten();
        }

        let corrected = match self.transcribe_session(&mut sess, &samples, db).await {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(()),
            Err(err) => return Err(err),
        };

        let llm_cfg = llm_config_from(&cfg, creds);
        let wav_bytes = cfg
            .save_recording_audio
            .then(|| encode_wav_pcm16(&samples, TARGET_SAMPLE_RATE));

        if mode == VoiceMode::Ask {
            return self
                .finish_ask_session(sess, &cfg, &llm_cfg, db, corrected, duration_ms, wav_bytes)
                .await;
        }

        self.finish_dictation_session(sess, &cfg, &llm_cfg, db, corrected, duration_ms, wav_bytes)
            .await
    }

    async fn transcribe_session(
        &self,
        sess: &mut ActiveSession,
        samples: &[i16],
        db: &Database,
    ) -> Result<Option<String>, AppError> {
        let mode = sess.mode;
        self.set_state(PipelineState::Transcribing, mode);
        let bytes = pcm16_to_le_bytes(samples);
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

        if raw_text.is_empty() {
            self.set_state(PipelineState::Idle, mode);
            self.emit_alert("No speech detected", true);
            return Ok(None);
        }

        let rules = db.list_correction_rules().unwrap_or_default();
        Ok(Some(apply_correction_rules(&raw_text, &rules)))
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Ask completion needs session + config snapshots"
    )]
    async fn finish_ask_session(
        &self,
        sess: ActiveSession,
        cfg: &AppConfig,
        llm_cfg: &LlmConfig,
        db: &Database,
        corrected: String,
        duration_ms: i64,
        wav_bytes: Option<Vec<u8>>,
    ) -> Result<(), AppError> {
        let mode = VoiceMode::Ask;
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
                llm_cfg,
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

        let history_id = self.persist_history(
            db,
            cfg,
            &sess,
            &corrected,
            &corrected,
            duration_ms,
            mode,
            Some(&answer),
            "ok",
            None,
            wav_bytes.as_deref(),
        )?;

        let _ = self.events.try_send(CoreEvent::AskCompleted {
            history_id,
            question: corrected,
            answer,
        });
        let _ = self.events.try_send(CoreEvent::HistoryUpdated);
        self.set_state(PipelineState::Idle, mode);
        Ok(())
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Dictation completion needs session + config snapshots"
    )]
    async fn finish_dictation_session(
        &self,
        sess: ActiveSession,
        cfg: &AppConfig,
        llm_cfg: &LlmConfig,
        db: &Database,
        corrected: String,
        duration_ms: i64,
        wav_bytes: Option<Vec<u8>>,
    ) -> Result<(), AppError> {
        let mode = sess.mode;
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
            match llm_provider.polish(llm_cfg, &polish_req).await {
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

        let history_id = self.persist_history(
            db,
            cfg,
            &sess,
            &corrected,
            &final_text,
            duration_ms,
            mode,
            None,
            &out_status,
            out_err.as_deref(),
            wav_bytes.as_deref(),
        )?;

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

    #[expect(
        clippy::too_many_arguments,
        reason = "Mirrors Database::insert_history fields"
    )]
    fn persist_history(
        &self,
        db: &Database,
        cfg: &AppConfig,
        sess: &ActiveSession,
        raw_text: &str,
        polished_text: &str,
        duration_ms: i64,
        mode: VoiceMode,
        answer_text: Option<&str>,
        output_status: &str,
        output_error: Option<&str>,
        wav_audio: Option<&[u8]>,
    ) -> Result<i64, AppError> {
        if !cfg.history_enabled {
            return Ok(0);
        }
        match db.insert_history(
            &sess.context.label,
            sess.context.family,
            &cfg.stt_provider,
            raw_text,
            polished_text,
            cfg.stt_language.as_deref(),
            duration_ms,
            mode,
            answer_text,
            output_status,
            output_error,
            wav_audio,
        ) {
            Ok(id) => {
                let _ = db.prune_history(cfg.history_max_entries, cfg.history_retention_days);
                Ok(id)
            }
            Err(err) => {
                self.set_state(PipelineState::Idle, mode);
                self.emit_alert(err.to_string(), true);
                Err(err)
            }
        }
    }
}

fn llm_config_from(cfg: &AppConfig, creds: &CredentialStore) -> LlmConfig {
    LlmConfig {
        provider: cfg.llm_provider.clone(),
        api_key: creds.get_llm_key(&cfg.llm_provider).unwrap_or_default(),
        model: cfg.llm_model.clone(),
        base_url: cfg.llm_base_url.clone(),
        max_tokens: cfg.llm_max_tokens,
        temperature: cfg.llm_temperature,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_stop_while_preparing_sets_flag() {
        let (tx, _rx) = async_channel::unbounded();
        let pipeline = Pipeline::new(tx, reqwest::Client::new());
        assert!(!pipeline.cancel_before_record.load(Ordering::SeqCst));
        pipeline.request_stop_while_preparing();
        assert!(pipeline.cancel_before_record.load(Ordering::SeqCst));
    }

    #[test]
    fn request_stop_while_preparing_can_be_consumed() {
        let (tx, _rx) = async_channel::unbounded();
        let pipeline = Pipeline::new(tx, reqwest::Client::new());
        pipeline.request_stop_while_preparing();
        assert!(pipeline.cancel_before_record.swap(false, Ordering::SeqCst));
        assert!(!pipeline.cancel_before_record.load(Ordering::SeqCst));
        assert_eq!(pipeline.current_state(), PipelineState::Idle);
    }

    #[test]
    fn clear_stop_while_preparing_resets_flag() {
        let (tx, _rx) = async_channel::unbounded();
        let pipeline = Pipeline::new(tx, reqwest::Client::new());
        pipeline.request_stop_while_preparing();
        pipeline.clear_stop_while_preparing();
        assert!(!pipeline.cancel_before_record.load(Ordering::SeqCst));
    }

    #[test]
    fn no_speech_alert_uses_short_capsule_copy() {
        let ko = I18n::new(Language::Ko).t("capsule.errors.stt_no_speech_detected");
        let en = I18n::new(Language::En).t("capsule.errors.stt_no_speech_detected");
        assert_eq!(ko, "음성 없음");
        assert_eq!(en, "No speech");
    }
}

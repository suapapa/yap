use crate::app_detector::{AppMapping, ContextFamily, ContextProfile};
use crate::audio::{list_input_devices, AudioInputDevice};
use crate::config::{load_config, save_config, AppConfig, HotkeyMode};
use crate::credentials::CredentialStore;
use crate::dictionary_io::apply_correction_rules;
use crate::error::{recover_mutex, recover_read, recover_write, AppError};
use crate::events::{CoreEvent, PipelineState, VoiceMode};
use crate::hotkey::{HotkeyEvent, HotkeyRole, HotkeyTriggerState, NativeHotkeyController};
use crate::llm::{self, LlmConfig, PolishRequest};
use crate::output::deliver_text;
use crate::pipeline::Pipeline;
use crate::storage::{CorrectionRule, Database, HistoryEntry, StatsSnapshot};
use crate::stt::apple_speech::{check_apple_speech_availability, AppleSpeechAvailability};
use crate::stt::{self, SttConfig};
use crate::voice_intent::VoiceIntent;
use async_channel::{Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use tokio::runtime::Runtime;

pub struct YapEngine {
    pub runtime: Runtime,
    pub config: RwLock<AppConfig>,
    pub db: Database,
    pub creds: CredentialStore,
    pub pipeline: Pipeline,
    pub events_tx: Sender<CoreEvent>,
    pub events_rx: Receiver<CoreEvent>,
    pub http_client: reqwest::Client,
    hotkeys: Mutex<Option<NativeHotkeyController>>,
    hotkey_error: Mutex<Option<String>>,
}

impl YapEngine {
    pub fn initialize() -> Result<Arc<Self>, AppError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()
            .map_err(|e| AppError::Config(format!("Tokio runtime error: {e}")))?;

        let config = load_config().unwrap_or_default();
        let db = Database::open_default()?;
        let creds = CredentialStore::default();
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .build()?;

        let (events_tx, events_rx) = async_channel::unbounded();
        let pipeline = Pipeline::new(events_tx.clone(), http_client.clone());

        let engine = Arc::new(Self {
            runtime,
            config: RwLock::new(config),
            db,
            creds,
            pipeline,
            events_tx,
            events_rx,
            http_client,
            hotkeys: Mutex::new(None),
            hotkey_error: Mutex::new(None),
        });

        engine.setup_hotkeys();
        Ok(engine)
    }

    fn setup_hotkeys(self: &Arc<Self>) {
        let weak = Arc::downgrade(self);
        let (controller, native_err) = NativeHotkeyController::new(move |ev| {
            if let Some(engine) = weak.upgrade() {
                engine.handle_hotkey_event(ev);
            }
        });

        let cfg = self.get_config();
        controller.update_native_roles(&cfg.hotkeys);

        *recover_mutex(&self.hotkey_error, "hotkey_error") = native_err.clone();
        *recover_mutex(&self.hotkeys, "hotkeys") = Some(controller);
        let _ = self.events_tx.try_send(CoreEvent::HotkeyError(native_err));
    }

    /// Retries installing the native Fn `CGEventTap` after the user grants Input Monitoring.
    ///
    /// No-ops when a tap is already running (`hotkey_error` is `None`) to avoid duplicate taps.
    pub fn retry_native_hotkeys(self: &Arc<Self>) {
        if self.hotkey_error().is_none() {
            return;
        }
        self.setup_hotkeys();
    }

    pub fn handle_hotkey_event(self: &Arc<Self>, ev: HotkeyEvent) {
        let mode = match ev.role {
            HotkeyRole::Dictation => VoiceMode::Dictation,
            HotkeyRole::Ask => VoiceMode::Ask,
            HotkeyRole::Translate => VoiceMode::Translate,
        };
        let hotkey_mode = self.get_config().hotkey_mode;
        let state = self.pipeline.current_state();

        match (hotkey_mode, ev.state) {
            (HotkeyMode::Hold, HotkeyTriggerState::Pressed) => {
                if state == PipelineState::Idle {
                    self.pipeline.clear_stop_while_preparing();
                    let eng = Arc::clone(self);
                    self.runtime.spawn(async move {
                        let cfg = eng.get_config();
                        let _ = eng
                            .pipeline
                            .start_recording(mode, &cfg, &eng.db, &eng.creds)
                            .await;
                    });
                }
            }
            (HotkeyMode::Hold, HotkeyTriggerState::Released) => {
                if state == PipelineState::Preparing || state == PipelineState::Idle {
                    // Idle covers the race where Pressed spawned start_recording but
                    // Preparing has not been published yet.
                    self.pipeline.request_stop_while_preparing();
                } else if state == PipelineState::Recording {
                    let eng = Arc::clone(self);
                    self.runtime.spawn(async move {
                        let _ = eng
                            .pipeline
                            .stop_recording(&eng.config, &eng.db, &eng.creds)
                            .await;
                    });
                }
            }
            (HotkeyMode::Toggle, HotkeyTriggerState::Pressed) => {
                let eng = Arc::clone(self);
                self.runtime.spawn(async move {
                    match eng.pipeline.current_state() {
                        PipelineState::Idle => {
                            eng.pipeline.clear_stop_while_preparing();
                            let cfg = eng.get_config();
                            let _ = eng
                                .pipeline
                                .start_recording(mode, &cfg, &eng.db, &eng.creds)
                                .await;
                        }
                        PipelineState::Preparing => {
                            eng.pipeline.request_stop_while_preparing();
                        }
                        PipelineState::Recording => {
                            let _ = eng
                                .pipeline
                                .stop_recording(&eng.config, &eng.db, &eng.creds)
                                .await;
                        }
                        _ => {}
                    }
                });
            }
            (HotkeyMode::Toggle, HotkeyTriggerState::Released) => {}
        }
    }

    /// Returns a snapshot of the current config.
    ///
    /// Recovers from a poisoned `RwLock` by logging and cloning the inner value
    /// rather than substituting [`AppConfig::default`], which would silently wipe settings.
    pub fn get_config(&self) -> AppConfig {
        recover_read(&self.config, "config").clone()
    }

    /// Persists and applies a new config, updating native hotkey role bindings.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Config`] / [`AppError::Json`] when the config file cannot be written.
    pub fn update_config(&self, next: AppConfig) -> Result<(), AppError> {
        save_config(&next)?;
        if let Some(ctrl) = recover_mutex(&self.hotkeys, "hotkeys").as_ref() {
            ctrl.update_native_roles(&next.hotkeys);
        }
        *recover_write(&self.config, "config") = next;
        let _ = self.events_tx.try_send(CoreEvent::ConfigUpdated);
        Ok(())
    }

    pub fn hotkey_error(&self) -> Option<String> {
        recover_mutex(&self.hotkey_error, "hotkey_error").clone()
    }

    pub fn toggle_recording(self: &Arc<Self>, mode: VoiceMode) {
        let eng = Arc::clone(self);
        self.runtime.spawn(async move {
            match eng.pipeline.current_state() {
                PipelineState::Idle => {
                    eng.pipeline.clear_stop_while_preparing();
                    let cfg = eng.get_config();
                    let _ = eng
                        .pipeline
                        .start_recording(mode, &cfg, &eng.db, &eng.creds)
                        .await;
                }
                PipelineState::Preparing => {
                    eng.pipeline.request_stop_while_preparing();
                }
                PipelineState::Recording => {
                    let _ = eng
                        .pipeline
                        .stop_recording(&eng.config, &eng.db, &eng.creds)
                        .await;
                }
                _ => {}
            }
        });
    }

    pub fn cancel_recording(self: &Arc<Self>) {
        let eng = Arc::clone(self);
        self.runtime.spawn(async move {
            eng.pipeline.cancel_recording().await;
        });
    }

    pub fn paste_last_transcript(&self) -> Result<(), AppError> {
        let Some(text) = self.db.latest_dictation_text()? else {
            return Err(AppError::Storage("No dictation history found".into()));
        };
        let cfg = self.get_config();
        deliver_text(&text, cfg.output_mode)?;
        Ok(())
    }

    pub fn retry_history_entry(self: &Arc<Self>, history_id: i64) -> Result<String, AppError> {
        let Some(wav_bytes) = self.db.get_history_audio(history_id)? else {
            return Err(AppError::Storage("No audio saved for this entry".into()));
        };
        if wav_bytes.len() <= 44 {
            return Err(AppError::Audio("Saved audio is empty".into()));
        }
        let pcm_bytes = &wav_bytes[44..];
        let cfg = self.get_config();
        let stt_key = self
            .creds
            .get_stt_key(&cfg.stt_provider)
            .unwrap_or_default();
        let llm_key = self
            .creds
            .get_llm_key(&cfg.llm_provider)
            .unwrap_or_default();
        let client = self.http_client.clone();

        let raw = self.runtime.block_on(async {
            let mut provider = stt::create_provider(
                &cfg.stt_provider,
                Some(&cfg.custom_whisper_base_url),
                Some(&cfg.custom_whisper_model),
                client,
            )?;
            let stt_cfg = SttConfig {
                api_key: stt_key,
                language: cfg.stt_language.clone(),
                smart_format: true,
                sample_rate: 16_000,
            };
            provider.connect(&stt_cfg).await?;
            provider.send_audio(pcm_bytes).await?;
            Ok::<String, AppError>(provider.disconnect().await?.unwrap_or_default())
        })?;

        let rules = self.db.list_correction_rules().unwrap_or_default();
        let corrected = apply_correction_rules(raw.trim(), &rules);
        let dictionary = self.db.list_dictionary().unwrap_or_default();
        let polished = if cfg.polish_enabled {
            let llm_cfg = LlmConfig {
                provider: cfg.llm_provider.clone(),
                api_key: llm_key,
                model: cfg.llm_model.clone(),
                base_url: cfg.llm_base_url.clone(),
                max_tokens: cfg.llm_max_tokens,
                temperature: cfg.llm_temperature,
            };
            let req = PolishRequest {
                raw_text: corrected.clone(),
                context: ContextProfile::default(),
                dictionary,
                personalization: cfg.personalization.clone(),
                mapped_custom_scene_id: None,
                target_lang: cfg.target_lang.clone(),
                selected_text: None,
                voice_intent: VoiceIntent::resolve(
                    VoiceMode::Dictation,
                    false,
                    cfg.translate_enabled,
                    &cfg.target_lang,
                ),
            };
            let client = self.http_client.clone();
            self.runtime
                .block_on(async move { llm::create_provider(client).polish(&llm_cfg, &req).await })
                .unwrap_or_else(|_| corrected.clone())
        } else {
            corrected.clone()
        };

        self.db
            .update_history_text(history_id, &corrected, &polished)?;
        let _ = self.events_tx.try_send(CoreEvent::HistoryUpdated);
        Ok(polished)
    }

    pub fn test_stt(&self) -> Result<String, AppError> {
        let cfg = self.get_config();
        let key = self
            .creds
            .get_stt_key(&cfg.stt_provider)
            .unwrap_or_default();
        let client = self.http_client.clone();
        self.runtime.block_on(async move {
            stt::test_stt_connection(
                &cfg.stt_provider,
                &cfg.custom_whisper_base_url,
                &cfg.custom_whisper_model,
                &key,
                cfg.stt_language.as_deref(),
                client,
            )
            .await
        })
    }

    pub fn test_llm(&self) -> Result<String, AppError> {
        let cfg = self.get_config();
        let key = self
            .creds
            .get_llm_key(&cfg.llm_provider)
            .unwrap_or_default();
        let llm_cfg = LlmConfig {
            provider: cfg.llm_provider,
            api_key: key,
            model: cfg.llm_model,
            base_url: cfg.llm_base_url,
            max_tokens: cfg.llm_max_tokens,
            temperature: cfg.llm_temperature,
        };
        let client = self.http_client.clone();
        self.runtime
            .block_on(async move { llm::test_llm_connection(&llm_cfg, client).await })
    }

    pub fn preview_scene(
        &self,
        sample_text: &str,
        family: ContextFamily,
    ) -> Result<String, AppError> {
        let cfg = self.get_config();
        let key = self
            .creds
            .get_llm_key(&cfg.llm_provider)
            .unwrap_or_default();
        let llm_cfg = LlmConfig {
            provider: cfg.llm_provider,
            api_key: key,
            model: cfg.llm_model,
            base_url: cfg.llm_base_url,
            max_tokens: cfg.llm_max_tokens,
            temperature: cfg.llm_temperature,
        };
        let req = PolishRequest {
            raw_text: sample_text.to_string(),
            context: ContextProfile {
                id: "preview".into(),
                label: family.display_name().into(),
                bundle_id: String::new(),
                family,
            },
            dictionary: self.db.list_dictionary().unwrap_or_default(),
            personalization: cfg.personalization,
            mapped_custom_scene_id: None,
            target_lang: cfg.target_lang,
            selected_text: None,
            voice_intent: VoiceIntent::resolve(VoiceMode::Dictation, false, false, "en"),
        };
        let client = self.http_client.clone();
        self.runtime
            .block_on(async move { llm::create_provider(client).polish(&llm_cfg, &req).await })
    }

    pub fn apple_speech_status(&self) -> AppleSpeechAvailability {
        let cfg = self.get_config();
        check_apple_speech_availability(cfg.stt_language.as_deref())
    }

    pub fn list_microphones(&self) -> Vec<AudioInputDevice> {
        list_input_devices().unwrap_or_default()
    }

    pub fn list_history(&self, query: &str, mode: Option<VoiceMode>) -> Vec<HistoryEntry> {
        self.db.list_history(query, mode, 200).unwrap_or_default()
    }

    pub fn stats(&self) -> StatsSnapshot {
        self.db.stats_snapshot().unwrap_or_default()
    }

    pub fn list_dictionary(&self) -> Vec<String> {
        self.db.list_dictionary().unwrap_or_default()
    }

    pub fn list_correction_rules(&self) -> Vec<CorrectionRule> {
        self.db.list_correction_rules().unwrap_or_default()
    }

    pub fn list_app_mappings(&self) -> Vec<AppMapping> {
        self.db.list_app_mappings().unwrap_or_default()
    }
}

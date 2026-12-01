use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Window};
use std::sync::Arc;
use std::time::Instant;
use yap_core::app_detector::AppMapping;
use yap_core::config::{AppConfig, ThemePreference};
use yap_core::engine::YapEngine;
use yap_core::events::{CapsuleAlert, PipelineState, VoiceMode};
use yap_core::storage::{CorrectionRule, HistoryEntry, StatsSnapshot};
use yap_scenes::i18n::{I18n, Language};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Home,
    Models,
    History,
    Personalization,
    Dictionary,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModelsSubTab {
    #[default]
    Stt,
    Llm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DictSubTab {
    #[default]
    Vocabulary,
    Corrections,
}

#[derive(Debug, Clone, Default)]
pub struct AskSession {
    pub question: String,
    pub answer: String,
    pub streaming: bool,
    pub copied: bool,
}

pub struct AppState {
    pub engine: Arc<YapEngine>,
    pub config: AppConfig,
    pub i18n: I18n,
    pub active_tab: ActiveTab,
    pub models_tab: ModelsSubTab,
    pub dict_tab: DictSubTab,

    // Live pipeline state
    pub pipeline_state: PipelineState,
    pub voice_mode: VoiceMode,
    pub recording_started_at: Option<Instant>,
    pub waveform_bars: [f32; 16],
    pub alert: Option<CapsuleAlert>,
    pub hotkey_error: Option<String>,

    // Data snapshots
    pub history: Vec<HistoryEntry>,
    pub history_query: String,
    pub history_mode_filter: Option<VoiceMode>,
    pub stats: StatsSnapshot,
    pub dictionary: Vec<String>,
    pub correction_rules: Vec<CorrectionRule>,
    pub app_mappings: Vec<AppMapping>,

    // Ask panel
    pub ask_session: AskSession,

    // Connection test feedback
    pub stt_test_status: Option<Result<String, String>>,
    pub llm_test_status: Option<Result<String, String>>,
    pub scene_preview_output: Option<Result<String, String>>,
    pub status_banner: Option<String>,
}

impl AppState {
    pub fn new(engine: Arc<YapEngine>) -> Self {
        let config = engine.get_config();
        let lang = Language::from_code(&config.ui_language);
        let history = engine.list_history("", None);
        let stats = engine.stats();
        let dictionary = engine.list_dictionary();
        let correction_rules = engine.list_correction_rules();
        let app_mappings = engine.list_app_mappings();
        let hotkey_error = engine.hotkey_error();

        Self {
            engine,
            config,
            i18n: I18n::new(lang),
            active_tab: ActiveTab::Home,
            models_tab: ModelsSubTab::Stt,
            dict_tab: DictSubTab::Vocabulary,
            pipeline_state: PipelineState::Idle,
            voice_mode: VoiceMode::Dictation,
            recording_started_at: None,
            waveform_bars: [0.0; 16],
            alert: None,
            hotkey_error,
            history,
            history_query: String::new(),
            history_mode_filter: None,
            stats,
            dictionary,
            correction_rules,
            app_mappings,
            ask_session: AskSession::default(),
            stt_test_status: None,
            llm_test_status: None,
            scene_preview_output: None,
            status_banner: None,
        }
    }

    pub fn refresh_data(&mut self) {
        self.history = self
            .engine
            .list_history(&self.history_query, self.history_mode_filter);
        self.stats = self.engine.stats();
        self.dictionary = self.engine.list_dictionary();
        self.correction_rules = self.engine.list_correction_rules();
        self.app_mappings = self.engine.list_app_mappings();
    }

    pub fn push_audio_level(&mut self, level: f32) {
        self.waveform_bars.rotate_left(1);
        self.waveform_bars[15] = level.clamp(0.0, 1.0);
    }

    pub fn save_config(&mut self, cx: &mut App, window: Option<&mut Window>) {
        let lang = Language::from_code(&self.config.ui_language);
        self.i18n.set_language(lang);
        apply_theme(self.config.theme, window, cx);
        if let Err(err) = self.engine.update_config(self.config.clone()) {
            self.status_banner = Some(err.to_string());
        }
    }
}

pub fn apply_theme(pref: ThemePreference, window: Option<&mut Window>, cx: &mut App) {
    match pref {
        ThemePreference::Light => Theme::change(ThemeMode::Light, window, cx),
        ThemePreference::Dark => Theme::change(ThemeMode::Dark, window, cx),
        ThemePreference::System => Theme::sync_system_appearance(window, cx),
    }
}

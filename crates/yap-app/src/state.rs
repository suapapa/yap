use gpui_kit::component::{white, Colorize as _, Theme, ThemeMode};
use gpui_kit::{App, Entity, Global, Window};
use std::sync::Arc;
use std::time::Instant;
use yap_core::app_detector::{list_installed_apps, AppMapping, InstalledApp};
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
    About,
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

/// GPUI global so `SettingField` get/set closures can reach Yap state from `&App`.
pub struct AppStateHandle(pub Entity<AppState>);

impl Global for AppStateHandle {}

pub fn app_state(cx: &App) -> Entity<AppState> {
    cx.global::<AppStateHandle>().0.clone()
}

pub fn update_app_config(cx: &mut App, mutate: impl FnOnce(&mut AppConfig)) {
    let entity = app_state(cx);
    entity.update(cx, |st, cx| {
        mutate(&mut st.config);
        st.save_config(cx, None);
        cx.notify();
    });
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
    pub installed_apps: Vec<InstalledApp>,
    /// Bumped when `installed_apps` is rescanned so the UI can rebuild the picker.
    pub installed_apps_gen: u64,

    // Ask panel
    pub ask_session: AskSession,

    // Connection test feedback
    pub stt_test_status: Option<Result<String, String>>,
    pub llm_test_status: Option<Result<String, String>>,
    pub scene_preview_output: Option<Result<String, String>>,
    /// Whether the active-scene prompt peek panel is open on Personalization.
    pub scene_prompt_peek_open: bool,
    /// Whether the polish-style prompt peek panel is open on Personalization.
    pub polish_style_prompt_peek_open: bool,
    /// Whether the context-family prompt peek panel is open on Personalization.
    pub context_family_prompt_peek_open: bool,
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
        let installed_apps = list_installed_apps();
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
            installed_apps,
            installed_apps_gen: 0,
            ask_session: AskSession::default(),
            stt_test_status: None,
            llm_test_status: None,
            scene_preview_output: None,
            scene_prompt_peek_open: false,
            polish_style_prompt_peek_open: false,
            context_family_prompt_peek_open: false,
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

    pub fn refresh_installed_apps(&mut self) {
        self.installed_apps = list_installed_apps();
        self.installed_apps_gen = self.installed_apps_gen.wrapping_add(1);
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
    enhance_button_hover_feedback(cx);
}

/// Default gpui-kit primary hover is nearly identical to the fill color
/// (e.g. light: neutral-900 → 800), so solid dark buttons feel inert.
fn enhance_button_hover_feedback(cx: &mut App) {
    Theme::update(cx, |theme| {
        if theme.is_dark() {
            // Dark gray default/secondary buttons: lift clearly on hover.
            let button_hover = theme.button.mix(white(), 0.78);
            let button_active = theme.button.mix(white(), 0.68);
            theme.button_hover = button_hover;
            theme.button_active = button_active;

            let secondary_hover = theme.secondary.mix(white(), 0.78);
            let secondary_active = theme.secondary.mix(white(), 0.68);
            theme.secondary_hover = secondary_hover;
            theme.button_secondary_hover = secondary_hover;
            theme.secondary_active = secondary_active;
            theme.button_secondary_active = secondary_active;

            // Near-white primary: darken enough to read as interactive.
            let primary_hover = theme.primary.mix(theme.background, 0.82);
            let primary_active = theme.primary.mix(theme.background, 0.68);
            theme.primary_hover = primary_hover;
            theme.button_primary_hover = primary_hover;
            theme.primary_active = primary_active;
            theme.button_primary_active = primary_active;

            // Ghost hover uses accent (already darkened further at 50% opacity).
            theme.accent = theme.accent.mix(white(), 0.82);
        } else {
            // Near-black primary: lighten well past neutral-800 so hover is obvious.
            // Leave primary_active alone (stock is already darker than idle).
            let primary_hover = theme.primary.mix(white(), 0.68);
            theme.primary_hover = primary_hover;
            theme.button_primary_hover = primary_hover;

            // Stock light theme sets secondary.hover == secondary (no feedback).
            let secondary_hover = theme.secondary.mix(theme.foreground, 0.9);
            let secondary_active = theme.secondary.mix(theme.foreground, 0.82);
            theme.secondary_hover = secondary_hover;
            theme.button_secondary_hover = secondary_hover;
            theme.secondary_active = secondary_active;
            theme.button_secondary_active = secondary_active;
        }
    });
}

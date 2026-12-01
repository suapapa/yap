use crate::state::AppState;
use crate::views::ui::{
    card_box, choice_item, choice_select, choice_select_row, keycap_row, muted_label,
    new_choice_select, sync_choice_select, ChoiceItem,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::select::{SearchableVec, Select, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Selectable as _, Sizable as _, Theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::audio::AudioInputDevice;
use yap_core::config::{HotkeyConfig, HotkeyMode, OutputMode, ThemePreference};
use yap_core::permissions::{
    is_accessibility_trusted, is_input_monitoring_granted, open_microphone_settings,
    open_speech_recognition_settings, request_accessibility_permission,
    request_input_monitoring_permission,
};
use yap_scenes::shortcut_rules::ShortcutBinding;

pub const TARGET_LANG_OFF: &str = "";
pub const DICTATION_PRESET_FN: &str = "fn";
pub const DICTATION_PRESET_OPT_SPACE: &str = "opt-space";

pub fn selected_microphone_id(microphone_device: Option<&str>) -> String {
    microphone_device.unwrap_or("").to_string()
}

pub fn build_microphone_items(
    default_label: &str,
    devices: &[AudioInputDevice],
    selected: Option<&str>,
    unavailable_suffix: &str,
) -> Vec<ChoiceItem> {
    let mut items = Vec::with_capacity(devices.len() + 2);
    items.push(choice_item("", default_label));

    for device in devices {
        let title = if device.is_default {
            format!("{} ({})", device.name, default_label)
        } else {
            device.name.clone()
        };
        items.push(choice_item(device.name.clone(), title));
    }

    if let Some(name) = selected {
        if !name.is_empty() && !items.iter().any(|item| item.id == name) {
            items.push(choice_item(
                name.to_string(),
                format!("{name} ({unavailable_suffix})"),
            ));
        }
    }

    items
}

pub fn hotkey_mode_id(mode: HotkeyMode) -> &'static str {
    match mode {
        HotkeyMode::Hold => "hold",
        HotkeyMode::Toggle => "toggle",
    }
}

pub fn parse_hotkey_mode(id: &str) -> Option<HotkeyMode> {
    match id {
        "hold" => Some(HotkeyMode::Hold),
        "toggle" => Some(HotkeyMode::Toggle),
        _ => None,
    }
}

pub fn output_mode_id(mode: OutputMode) -> &'static str {
    match mode {
        OutputMode::AutoKeyboard => "auto",
        OutputMode::ClipboardPaste => "clipboard",
        OutputMode::CopyOnly => "copy",
    }
}

pub fn parse_output_mode(id: &str) -> Option<OutputMode> {
    match id {
        "auto" => Some(OutputMode::AutoKeyboard),
        "clipboard" => Some(OutputMode::ClipboardPaste),
        "copy" => Some(OutputMode::CopyOnly),
        _ => None,
    }
}

pub fn theme_pref_id(pref: ThemePreference) -> &'static str {
    match pref {
        ThemePreference::System => "system",
        ThemePreference::Light => "light",
        ThemePreference::Dark => "dark",
    }
}

pub fn parse_theme_pref(id: &str) -> Option<ThemePreference> {
    match id {
        "system" => Some(ThemePreference::System),
        "light" => Some(ThemePreference::Light),
        "dark" => Some(ThemePreference::Dark),
        _ => None,
    }
}

pub fn dictation_preset_id(binding: &ShortcutBinding) -> String {
    if binding.primary.eq_ignore_ascii_case("fn") && binding.modifiers.is_empty() {
        DICTATION_PRESET_FN.to_string()
    } else if binding.modifiers == ["Option".to_string()] && binding.primary == "Space" {
        DICTATION_PRESET_OPT_SPACE.to_string()
    } else {
        String::new()
    }
}

pub fn target_lang_id(translate_enabled: bool, target_lang: &str) -> String {
    if translate_enabled {
        target_lang.to_string()
    } else {
        TARGET_LANG_OFF.to_string()
    }
}

pub struct SettingsInputs {
    pub hotkey_mode: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub dictation_preset: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub output_mode: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub target_lang: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub microphone: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub theme: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub ui_language: Entity<SelectState<SearchableVec<ChoiceItem>>>,
}

impl SettingsInputs {
    pub fn new(state_entity: &Entity<AppState>, window: &mut Window, cx: &mut App) -> Self {
        let labels = SettingsChoiceLabels::from_state(state_entity, cx);
        let cfg = state_entity.read(cx).config.clone();
        let devices = state_entity.read(cx).engine.list_microphones();

        Self {
            hotkey_mode: new_choice_select(
                labels.hotkey_mode_items(),
                hotkey_mode_id(cfg.hotkey_mode),
                false,
                window,
                cx,
            ),
            dictation_preset: new_choice_select(
                labels.dictation_preset_items(),
                &dictation_preset_id(&cfg.hotkeys.dictation),
                false,
                window,
                cx,
            ),
            output_mode: new_choice_select(
                labels.output_mode_items(),
                output_mode_id(cfg.output_mode),
                false,
                window,
                cx,
            ),
            target_lang: new_choice_select(
                labels.target_lang_items(),
                &target_lang_id(cfg.translate_enabled, &cfg.target_lang),
                true,
                window,
                cx,
            ),
            microphone: new_choice_select(
                build_microphone_items(
                    &labels.mic_default,
                    &devices,
                    cfg.microphone_device.as_deref(),
                    &labels.mic_unavailable_short,
                ),
                &selected_microphone_id(cfg.microphone_device.as_deref()),
                true,
                window,
                cx,
            ),
            theme: new_choice_select(
                labels.theme_items(),
                theme_pref_id(cfg.theme),
                false,
                window,
                cx,
            ),
            ui_language: new_choice_select(
                labels.ui_language_items(),
                &cfg.ui_language,
                false,
                window,
                cx,
            ),
        }
    }

    pub fn sync_from_config(
        &self,
        state_entity: &Entity<AppState>,
        force_labels: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let labels = SettingsChoiceLabels::from_state(state_entity, cx);
        let cfg = state_entity.read(cx).config.clone();
        let devices = state_entity.read(cx).engine.list_microphones();

        sync_choice_select(
            &self.hotkey_mode,
            force_labels.then(|| labels.hotkey_mode_items()),
            hotkey_mode_id(cfg.hotkey_mode),
            window,
            cx,
        );
        sync_choice_select(
            &self.dictation_preset,
            force_labels.then(|| labels.dictation_preset_items()),
            &dictation_preset_id(&cfg.hotkeys.dictation),
            window,
            cx,
        );
        sync_choice_select(
            &self.output_mode,
            force_labels.then(|| labels.output_mode_items()),
            output_mode_id(cfg.output_mode),
            window,
            cx,
        );
        sync_choice_select(
            &self.target_lang,
            force_labels.then(|| labels.target_lang_items()),
            &target_lang_id(cfg.translate_enabled, &cfg.target_lang),
            window,
            cx,
        );
        sync_choice_select(
            &self.microphone,
            force_labels.then(|| {
                build_microphone_items(
                    &labels.mic_default,
                    &devices,
                    cfg.microphone_device.as_deref(),
                    &labels.mic_unavailable_short,
                )
            }),
            &selected_microphone_id(cfg.microphone_device.as_deref()),
            window,
            cx,
        );
        sync_choice_select(
            &self.theme,
            force_labels.then(|| labels.theme_items()),
            theme_pref_id(cfg.theme),
            window,
            cx,
        );
        sync_choice_select(
            &self.ui_language,
            force_labels.then(|| labels.ui_language_items()),
            &cfg.ui_language,
            window,
            cx,
        );
    }
}

struct SettingsChoiceLabels {
    hold: String,
    toggle: String,
    output_auto: String,
    output_clipboard: String,
    output_copy: String,
    do_not_translate: String,
    mic_default: String,
    mic_unavailable_short: String,
    theme_system: String,
    theme_light: String,
    theme_dark: String,
}

impl SettingsChoiceLabels {
    fn from_state(state_entity: &Entity<AppState>, cx: &App) -> Self {
        let s = state_entity.read(cx);
        Self {
            hold: s.i18n.t("settings.holdToTalk"),
            toggle: s.i18n.t("settings.toggleOnOff"),
            output_auto: s.i18n.t("settings.autoKeyboard"),
            output_clipboard: s.i18n.t("settings.clipboardPaste"),
            output_copy: s.i18n.t("settings.copyOnly"),
            do_not_translate: s.i18n.t("settings.doNotTranslate"),
            mic_default: s.i18n.t("settings.micSystemDefault"),
            mic_unavailable_short: s.i18n.t("settings.micUnavailableShort"),
            theme_system: s.i18n.t("generalPane.appearanceSystem"),
            theme_light: s.i18n.t("generalPane.appearanceLight"),
            theme_dark: s.i18n.t("generalPane.appearanceDark"),
        }
    }

    fn hotkey_mode_items(&self) -> Vec<ChoiceItem> {
        vec![
            choice_item("hold", self.hold.clone()),
            choice_item("toggle", self.toggle.clone()),
        ]
    }

    fn dictation_preset_items(&self) -> Vec<ChoiceItem> {
        vec![
            choice_item(DICTATION_PRESET_FN, "Fn"),
            choice_item(DICTATION_PRESET_OPT_SPACE, "⌥ + Space"),
        ]
    }

    fn output_mode_items(&self) -> Vec<ChoiceItem> {
        vec![
            choice_item("auto", self.output_auto.clone()),
            choice_item("clipboard", self.output_clipboard.clone()),
            choice_item("copy", self.output_copy.clone()),
        ]
    }

    fn target_lang_items(&self) -> Vec<ChoiceItem> {
        let mut items = vec![choice_item(TARGET_LANG_OFF, self.do_not_translate.clone())];
        items.extend(
            ["en", "ko", "ja", "zh-Hans", "es", "fr", "de"]
                .into_iter()
                .map(|lang| choice_item(lang, lang)),
        );
        items
    }

    fn theme_items(&self) -> Vec<ChoiceItem> {
        vec![
            choice_item("system", self.theme_system.clone()),
            choice_item("light", self.theme_light.clone()),
            choice_item("dark", self.theme_dark.clone()),
        ]
    }

    fn ui_language_items(&self) -> Vec<ChoiceItem> {
        vec![choice_item("ko", "한국어"), choice_item("en", "English")]
    }
}

pub fn render_settings(
    state_entity: &Entity<AppState>,
    inputs: &SettingsInputs,
    cx: &mut App,
) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let cfg = s.config.clone();
    let hotkey_err = s.hotkey_error.clone();
    let mics = s.engine.list_microphones();
    let ax_ok = is_accessibility_trusted();
    let input_ok = is_input_monitoring_granted();
    let speech_avail = s.engine.apple_speech_status();

    let section_title = s.i18n.t("settings.hotkey");
    let trigger_label = s.i18n.t("generalPane.triggerMode");
    let dictation_title = s.i18n.t("shortcuts.dictateTitle");
    let dictation_desc = s.i18n.t("shortcuts.dictateDesc");
    let ask_title = s.i18n.t("shortcuts.askTitle");
    let ask_desc = s.i18n.t("shortcuts.askDesc");
    let translate_title = s.i18n.t("shortcuts.translateTitle");
    let translate_desc = s.i18n.t("shortcuts.translateDesc");
    let preset_label = s.i18n.t("shortcuts.dictationPreset");
    let restore_default = s.i18n.t("shortcuts.restoreDefault");
    let restore_all = s.i18n.t("shortcuts.restoreAllDefaults");
    let current_label = s.i18n.t("shortcuts.currentCombo");
    let settings_title = s.i18n.t("nav.settings");
    let output_section = s.i18n.t("settings.outputAndRecording");
    let output_strategy = s.i18n.t("settings.outputStrategy");
    let selected_text_label = s.i18n.t("settings.selectedTextContext");
    let hide_capsule_label = s.i18n.t("settings.hideCapsuleWhenIdle");
    let target_lang_label = s.i18n.t("settings.targetLanguage");
    let mic_label = s.i18n.t("settings.microphone");
    let mic_refresh_label = s.i18n.t("settings.micRefresh");
    let mic_unavailable_label = s.i18n.t("settings.micUnavailable");
    let mic_search_placeholder = s.i18n.t("settings.micSearchPlaceholder");
    let mic_missing = cfg
        .microphone_device
        .as_ref()
        .is_some_and(|name| !mics.iter().any(|m| &m.name == name));
    let appearance_section = s.i18n.t("settings.appearanceAndLanguage");
    let theme_label = s.i18n.t("settings.themeLabel");
    let ui_lang_label = s.i18n.t("settings.uiLanguageLabel");
    let permissions_section = s.i18n.t("settings.macosPermissions");
    let accessibility_label = s.i18n.t("settings.accessibilityLabel");
    let granted_label = s.i18n.t("settings.accessibilityGranted");
    let not_granted_label = s.i18n.t("settings.notGranted");
    let open_settings_label = s.i18n.t("capsule.alerts.openSystemSettings");
    let mic_access_label = s.i18n.t("settings.microphoneAccess");
    let apple_speech_label = s.i18n.t("settings.appleSpeechLabel");
    let speech_ready_label = s.i18n.t("onboarding.permissions.status.ready");
    let check_settings_label = s.i18n.t("settings.checkSettings");
    let input_monitoring_label = s.i18n.t("settings.inputMonitoring");
    let permission_signing_hint = s.i18n.t("settings.permissionSigningHint");

    let dict_combo = cfg.hotkeys.dictation.format_combo();
    let ask_combo = cfg.hotkeys.ask.format_combo();
    let translate_combo = cfg.hotkeys.translate.format_combo();
    let defaults = HotkeyConfig::default();

    v_flex()
        .gap_5()
        .w_full()
        .min_w_0()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child(settings_title),
        )
        .child(
            card_box(&theme).child(
                v_flex()
                    .gap_4()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(section_title),
                    )
                    .when_some(hotkey_err, |el, err| el.child(Tag::warning().child(err)))
                    .child(choice_select_row(
                        muted_label(trigger_label, &theme),
                        &inputs.hotkey_mode,
                    ))
                    .child(shortcut_guide_row(
                        &dictation_title,
                        &dictation_desc,
                        &current_label,
                        &dict_combo,
                        &theme,
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(muted_label(preset_label, &theme))
                            .child(
                                div()
                                    .w(px(180.))
                                    .min_w(px(140.))
                                    .flex_shrink_0()
                                    .child(choice_select(&inputs.dictation_preset)),
                            ),
                    ))
                    .child(shortcut_guide_row(
                        &ask_title,
                        &ask_desc,
                        &current_label,
                        &ask_combo,
                        &theme,
                        {
                            let ent = state_entity.clone();
                            let default_ask = defaults.ask.clone();
                            let is_default = cfg.hotkeys.ask == defaults.ask;
                            Button::new("ask-restore")
                                .label(restore_default.clone())
                                .small()
                                .outline()
                                .selected(is_default)
                                .on_click(move |_, window, cx| {
                                    ent.update(cx, |st, cx| {
                                        st.config.hotkeys.ask = default_ask.clone();
                                        st.save_config(cx, Some(window));
                                        cx.notify();
                                    });
                                })
                        },
                    ))
                    .child(shortcut_guide_row(
                        &translate_title,
                        &translate_desc,
                        &current_label,
                        &translate_combo,
                        &theme,
                        {
                            let ent = state_entity.clone();
                            let default_translate = defaults.translate.clone();
                            let is_default = cfg.hotkeys.translate == defaults.translate;
                            Button::new("translate-restore")
                                .label(restore_default)
                                .small()
                                .outline()
                                .selected(is_default)
                                .on_click(move |_, window, cx| {
                                    ent.update(cx, |st, cx| {
                                        st.config.hotkeys.translate = default_translate.clone();
                                        st.save_config(cx, Some(window));
                                        cx.notify();
                                    });
                                })
                        },
                    ))
                    .child({
                        let ent = state_entity.clone();
                        Button::new("hotkeys-restore-all")
                            .label(restore_all)
                            .small()
                            .outline()
                            .on_click(move |_, window, cx| {
                                ent.update(cx, |st, cx| {
                                    st.config.hotkeys = HotkeyConfig::default();
                                    st.save_config(cx, Some(window));
                                    cx.notify();
                                });
                            })
                    }),
            ),
        )
        .child(
            card_box(&theme).child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(output_section),
                    )
                    .child(choice_select_row(
                        muted_label(output_strategy, &theme),
                        &inputs.output_mode,
                    ))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(muted_label(selected_text_label, &theme))
                            .child({
                                let ent = state_entity.clone();
                                Switch::new("sel-ctx-sw")
                                    .checked(cfg.selected_text_context_enabled)
                                    .on_change(move |checked, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.selected_text_context_enabled = *checked;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(muted_label(hide_capsule_label, &theme))
                            .child({
                                let ent = state_entity.clone();
                                Switch::new("cap-hide-sw")
                                    .checked(cfg.capsule_auto_hide)
                                    .on_change(move |checked, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.capsule_auto_hide = *checked;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .child(
                        div().w_full().min_w_0().child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .items_center()
                                .w_full()
                                .min_w_0()
                                .child(muted_label(target_lang_label, &theme))
                                .child(
                                    div().w(px(280.)).min_w(px(200.)).flex_shrink_0().child(
                                        Select::new(&inputs.target_lang)
                                            .small()
                                            .highlight_matches(true),
                                    ),
                                ),
                        ),
                    )
                    .child(
                        v_flex()
                            .gap_2()
                            .w_full()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .items_center()
                                    .w_full()
                                    .min_w_0()
                                    .child(muted_label(mic_label, &theme))
                                    .child(
                                        div().w(px(320.)).min_w(px(220.)).flex_shrink_0().child(
                                            Select::new(&inputs.microphone)
                                                .small()
                                                .highlight_matches(true)
                                                .search_placeholder(mic_search_placeholder),
                                        ),
                                    )
                                    .child({
                                        let ent = state_entity.clone();
                                        let mic = inputs.microphone.clone();
                                        Button::new("mic-refresh")
                                            .label(mic_refresh_label)
                                            .small()
                                            .outline()
                                            .on_click(move |_, window, cx| {
                                                let labels =
                                                    SettingsChoiceLabels::from_state(&ent, cx);
                                                let selected =
                                                    ent.read(cx).config.microphone_device.clone();
                                                let devices =
                                                    ent.read(cx).engine.list_microphones();
                                                sync_choice_select(
                                                    &mic,
                                                    Some(build_microphone_items(
                                                        &labels.mic_default,
                                                        &devices,
                                                        selected.as_deref(),
                                                        &labels.mic_unavailable_short,
                                                    )),
                                                    &selected_microphone_id(selected.as_deref()),
                                                    window,
                                                    cx,
                                                );
                                                ent.update(cx, |_, cx| cx.notify());
                                            })
                                    }),
                            )
                            .when(mic_missing, |el| {
                                el.child(Tag::warning().child(mic_unavailable_label))
                            }),
                    ),
            ),
        )
        .child(
            card_box(&theme).child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(appearance_section),
                    )
                    .child(choice_select_row(
                        muted_label(theme_label, &theme),
                        &inputs.theme,
                    ))
                    .child(choice_select_row(
                        muted_label(ui_lang_label, &theme),
                        &inputs.ui_language,
                    )),
            ),
        )
        .child(
            card_box(&theme).child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(permissions_section),
                    )
                    .when(!ax_ok || !input_ok, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(permission_signing_hint),
                        )
                    })
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(muted_label(accessibility_label, &theme))
                                    .child(if ax_ok {
                                        Tag::success().child(granted_label.clone())
                                    } else {
                                        Tag::warning().child(not_granted_label.clone())
                                    }),
                            )
                            .child({
                                let ent = state_entity.clone();
                                Button::new("perm-ax")
                                    .label(open_settings_label.clone())
                                    .small()
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let _ = request_accessibility_permission();
                                        ent.read(cx).engine.retry_native_hotkeys();
                                        ent.update(cx, |st, cx| {
                                            st.hotkey_error = st.engine.hotkey_error();
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(muted_label(input_monitoring_label, &theme))
                                    .child(if input_ok {
                                        Tag::success().child(granted_label)
                                    } else {
                                        Tag::warning().child(not_granted_label)
                                    }),
                            )
                            .child({
                                let ent = state_entity.clone();
                                Button::new("perm-input")
                                    .label(open_settings_label.clone())
                                    .small()
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let _ = request_input_monitoring_permission();
                                        ent.read(cx).engine.retry_native_hotkeys();
                                        ent.update(cx, |st, cx| {
                                            st.hotkey_error = st.engine.hotkey_error();
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(muted_label(mic_access_label, &theme))
                            .child(
                                Button::new("perm-mic")
                                    .label(open_settings_label.clone())
                                    .small()
                                    .outline()
                                    .on_click(|_, _, _| open_microphone_settings()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(muted_label(apple_speech_label, &theme))
                                    .child(if speech_avail.ready {
                                        Tag::success().child(speech_ready_label)
                                    } else {
                                        Tag::secondary().child(check_settings_label)
                                    }),
                            )
                            .child(
                                Button::new("perm-speech")
                                    .label(open_settings_label)
                                    .small()
                                    .outline()
                                    .on_click(|_, _, _| open_speech_recognition_settings()),
                            ),
                    ),
            ),
        )
}

fn shortcut_guide_row(
    title: &str,
    desc: &str,
    current_label: &str,
    combo: &str,
    theme: &Theme,
    actions: impl IntoElement,
) -> impl IntoElement {
    v_flex()
        .gap_2()
        .w_full()
        .min_w_0()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(title.to_string()),
        )
        .child(muted_label(desc.to_string(), theme))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap_3()
                .justify_between()
                .items_center()
                .flex_wrap()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(muted_label(current_label.to_string(), theme))
                        .child(keycap_row(combo, theme)),
                )
                .child(actions),
        )
}

use crate::state::AppState;
use crate::views::ui::{card_box, eid, keycap_row, muted_label};
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Selectable as _, Sizable as _, Theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::config::{HotkeyConfig, HotkeyMode, OutputMode, ThemePreference};
use yap_core::permissions::{
    is_accessibility_trusted, open_input_monitoring_settings, open_microphone_settings,
    open_speech_recognition_settings, request_accessibility_permission,
};
use yap_scenes::shortcut_rules::ShortcutBinding;

pub fn render_settings(state_entity: &Entity<AppState>, cx: &mut App) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let cfg = s.config.clone();
    let hotkey_err = s.hotkey_error.clone();
    let mics = s.engine.list_microphones();
    let ax_ok = is_accessibility_trusted();
    let speech_avail = s.engine.apple_speech_status();

    let section_title = s.i18n.t("settings.hotkey");
    let trigger_label = s.i18n.t("generalPane.triggerMode");
    let hold_label = s.i18n.t("settings.holdToTalk");
    let toggle_label = s.i18n.t("settings.toggleOnOff");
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
    let output_auto = s.i18n.t("settings.autoKeyboard");
    let output_clipboard = s.i18n.t("settings.clipboardPaste");
    let output_copy = s.i18n.t("settings.copyOnly");
    let selected_text_label = s.i18n.t("settings.selectedTextContext");
    let hide_capsule_label = s.i18n.t("settings.hideCapsuleWhenIdle");
    let target_lang_label = s.i18n.t("settings.targetLanguage");
    let mic_label = s.i18n.t("settings.microphone");
    let mic_default_label = s.i18n.t("settings.micSystemDefault");
    let appearance_section = s.i18n.t("settings.appearanceAndLanguage");
    let theme_label = s.i18n.t("settings.themeLabel");
    let theme_system = s.i18n.t("generalPane.appearanceSystem");
    let theme_light = s.i18n.t("generalPane.appearanceLight");
    let theme_dark = s.i18n.t("generalPane.appearanceDark");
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
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .flex_wrap()
                            .child(muted_label(trigger_label, &theme))
                            .child({
                                let ent = state_entity.clone();
                                Button::new("hk-hold")
                                    .label(hold_label)
                                    .small()
                                    .selected(cfg.hotkey_mode == HotkeyMode::Hold)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.hotkey_mode = HotkeyMode::Hold;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("hk-toggle")
                                    .label(toggle_label)
                                    .small()
                                    .selected(cfg.hotkey_mode == HotkeyMode::Toggle)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.hotkey_mode = HotkeyMode::Toggle;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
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
                            .child({
                                let ent = state_entity.clone();
                                Button::new("preset-fn")
                                    .label("Fn")
                                    .small()
                                    .selected(
                                        cfg.hotkeys.dictation.primary.eq_ignore_ascii_case("fn"),
                                    )
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.hotkeys.dictation =
                                                ShortcutBinding::new(vec![], "Fn");
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("preset-opt-space")
                                    .label("⌥ + Space")
                                    .small()
                                    .selected(
                                        cfg.hotkeys.dictation.modifiers
                                            == vec!["Option".to_string()]
                                            && cfg.hotkeys.dictation.primary == "Space",
                                    )
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.hotkeys.dictation = ShortcutBinding::new(
                                                vec!["Option".into()],
                                                "Space",
                                            );
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            }),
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
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(muted_label(output_strategy, &theme))
                            .children(
                                [
                                    (OutputMode::AutoKeyboard, output_auto, "auto"),
                                    (OutputMode::ClipboardPaste, output_clipboard, "clipboard"),
                                    (OutputMode::CopyOnly, output_copy, "copy"),
                                ]
                                .into_iter()
                                .map(|(mode, label, id)| {
                                    let ent = state_entity.clone();
                                    Button::new(eid("out-mode", id))
                                        .label(label)
                                        .small()
                                        .selected(cfg.output_mode == mode)
                                        .outline()
                                        .on_click(move |_, window, cx| {
                                            ent.update(cx, |st, cx| {
                                                st.config.output_mode = mode;
                                                st.save_config(cx, Some(window));
                                                cx.notify();
                                            });
                                        })
                                }),
                            ),
                    )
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
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(muted_label(target_lang_label, &theme))
                            .children(
                                ["en", "ko", "ja", "zh-Hans", "es", "fr", "de"]
                                    .into_iter()
                                    .map(|lang| {
                                        let ent = state_entity.clone();
                                        Button::new(eid("tlang", lang))
                                            .label(lang)
                                            .small()
                                            .selected(cfg.target_lang == lang)
                                            .outline()
                                            .on_click(move |_, window, cx| {
                                                ent.update(cx, |st, cx| {
                                                    st.config.target_lang = lang.to_string();
                                                    st.save_config(cx, Some(window));
                                                    cx.notify();
                                                });
                                            })
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(muted_label(mic_label, &theme))
                            .child({
                                let ent = state_entity.clone();
                                Button::new("mic-default")
                                    .label(mic_default_label)
                                    .small()
                                    .selected(cfg.microphone_device.is_none())
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.microphone_device = None;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })
                            .children(mics.into_iter().map(|m| {
                                let ent = state_entity.clone();
                                let name = m.name.clone();
                                let selected =
                                    cfg.microphone_device.as_deref() == Some(name.as_str());
                                Button::new(eid("mic", &name))
                                    .label(name.clone())
                                    .small()
                                    .selected(selected)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.microphone_device = Some(name.clone());
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })),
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
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(muted_label(theme_label, &theme))
                            .children(
                                [
                                    (ThemePreference::System, theme_system, "system"),
                                    (ThemePreference::Light, theme_light, "light"),
                                    (ThemePreference::Dark, theme_dark, "dark"),
                                ]
                                .into_iter()
                                .map(|(pref, label, id)| {
                                    let ent = state_entity.clone();
                                    Button::new(eid("theme", id))
                                        .label(label)
                                        .small()
                                        .selected(cfg.theme == pref)
                                        .outline()
                                        .on_click(move |_, window, cx| {
                                            ent.update(cx, |st, cx| {
                                                st.config.theme = pref;
                                                st.save_config(cx, Some(window));
                                                cx.notify();
                                            });
                                        })
                                }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(muted_label(ui_lang_label, &theme))
                            .children([("ko", "한국어"), ("en", "English")].into_iter().map(
                                |(code, label)| {
                                    let ent = state_entity.clone();
                                    Button::new(eid("uilang", code))
                                        .label(label)
                                        .small()
                                        .selected(cfg.ui_language == code)
                                        .outline()
                                        .on_click(move |_, window, cx| {
                                            ent.update(cx, |st, cx| {
                                                st.config.ui_language = code.to_string();
                                                st.save_config(cx, Some(window));
                                                cx.notify();
                                            });
                                        })
                                },
                            )),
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
                            .child(permissions_section),
                    )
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
                            .child(
                                Button::new("perm-ax")
                                    .label(open_settings_label.clone())
                                    .small()
                                    .outline()
                                    .on_click(|_, _, _| {
                                        let _ = request_accessibility_permission();
                                    }),
                            ),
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
                                        Tag::success().child(speech_ready_label.clone())
                                    } else {
                                        Tag::secondary().child(check_settings_label.clone())
                                    }),
                            )
                            .child(
                                Button::new("perm-speech")
                                    .label(open_settings_label.clone())
                                    .small()
                                    .outline()
                                    .on_click(|_, _, _| open_speech_recognition_settings()),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(muted_label(input_monitoring_label, &theme))
                            .child(
                                Button::new("perm-input")
                                    .label(open_settings_label)
                                    .small()
                                    .outline()
                                    .on_click(|_, _, _| open_input_monitoring_settings()),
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

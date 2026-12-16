use crate::state::{app_state, update_app_config, AppState};
use crate::views::ui::{keycap_row, muted_label};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::group_box::GroupBoxVariant;
use gpui_kit::component::setting::{
    SettingField, SettingGroup, SettingItem, SettingPage, Settings, SettingsState,
};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme as _, IconName, Selectable as _, Sizable as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::rc::Rc;
use yap_core::config::{AppConfig, HotkeyConfig, HotkeyMode, OutputMode, ThemePreference};
use yap_core::output::copy_to_clipboard;
use yap_core::permissions::{
    is_accessibility_trusted, is_input_monitoring_granted, open_microphone_settings,
    open_speech_recognition_settings, request_accessibility_permission,
    request_input_monitoring_permission,
};
use yap_scenes::shortcut_rules::ShortcutBinding;

/// Resets current + legacy (`io.yap.desktop`) Accessibility / Input Monitoring TCC rows.
const TCC_RESET_COMMAND: &str = concat!(
    "tccutil reset Accessibility dev.homin.yap && ",
    "tccutil reset ListenEvent dev.homin.yap && ",
    "tccutil reset Accessibility io.yap.desktop && ",
    "tccutil reset ListenEvent io.yap.desktop"
);

pub const TARGET_LANG_OFF: &str = "";
pub const HOTKEY_PRESET_FN: &str = "fn";
pub const HOTKEY_PRESET_FN_SPACE: &str = "fn-space";
pub const HOTKEY_PRESET_FN_LEFT_SHIFT: &str = "fn-leftshift";
pub const HOTKEY_PRESET_OPT_SPACE: &str = "opt-space";
pub const HOTKEY_PRESET_OPT_LEFT_SHIFT: &str = "opt-leftshift";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HotkeySlot {
    Dictation,
    Ask,
    Translate,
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

pub fn hotkey_preset_binding(id: &str) -> Option<ShortcutBinding> {
    match id {
        HOTKEY_PRESET_FN => Some(ShortcutBinding::new(vec![], "Fn")),
        HOTKEY_PRESET_FN_SPACE => Some(ShortcutBinding::new(vec!["Fn".into()], "Space")),
        HOTKEY_PRESET_FN_LEFT_SHIFT => Some(ShortcutBinding::new(vec!["Fn".into()], "LeftShift")),
        HOTKEY_PRESET_OPT_SPACE => Some(ShortcutBinding::new(vec!["Option".into()], "Space")),
        HOTKEY_PRESET_OPT_LEFT_SHIFT => {
            Some(ShortcutBinding::new(vec!["Option".into()], "LeftShift"))
        }
        _ => None,
    }
}

pub fn hotkey_preset_id(binding: &ShortcutBinding) -> String {
    let primary = binding.primary.to_ascii_lowercase();
    let mods: Vec<String> = binding
        .modifiers
        .iter()
        .map(|m| m.to_ascii_lowercase())
        .collect();
    if mods.is_empty() && primary == "fn" {
        HOTKEY_PRESET_FN.to_string()
    } else if mods.len() == 1 && mods[0] == "fn" && primary == "space" {
        HOTKEY_PRESET_FN_SPACE.to_string()
    } else if mods.len() == 1 && mods[0] == "fn" && primary == "leftshift" {
        HOTKEY_PRESET_FN_LEFT_SHIFT.to_string()
    } else if mods.len() == 1 && (mods[0] == "option" || mods[0] == "alt") && primary == "space" {
        HOTKEY_PRESET_OPT_SPACE.to_string()
    } else if mods.len() == 1 && (mods[0] == "option" || mods[0] == "alt") && primary == "leftshift"
    {
        HOTKEY_PRESET_OPT_LEFT_SHIFT.to_string()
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

fn hotkey_preset_options() -> Vec<(SharedString, SharedString)> {
    vec![
        (HOTKEY_PRESET_FN.into(), "Fn".into()),
        (HOTKEY_PRESET_FN_SPACE.into(), "Fn + Space".into()),
        (HOTKEY_PRESET_FN_LEFT_SHIFT.into(), "Fn + Left Shift".into()),
        (HOTKEY_PRESET_OPT_SPACE.into(), "⌥ + Space".into()),
        (HOTKEY_PRESET_OPT_LEFT_SHIFT.into(), "⌥ + Left Shift".into()),
    ]
}

fn slot_binding(cfg: &HotkeyConfig, slot: HotkeySlot) -> &ShortcutBinding {
    match slot {
        HotkeySlot::Dictation => &cfg.dictation,
        HotkeySlot::Ask => &cfg.ask,
        HotkeySlot::Translate => &cfg.translate,
    }
}

fn set_slot_binding(cfg: &mut HotkeyConfig, slot: HotkeySlot, binding: ShortcutBinding) {
    match slot {
        HotkeySlot::Dictation => cfg.dictation = binding,
        HotkeySlot::Ask => cfg.ask = binding,
        HotkeySlot::Translate => cfg.translate = binding,
    }
}

fn assign_hotkey_preset(cfg: &mut AppConfig, slot: HotkeySlot, binding: ShortcutBinding) {
    let previous = slot_binding(&cfg.hotkeys, slot).clone();
    if previous == binding {
        return;
    }

    let owner = [
        HotkeySlot::Dictation,
        HotkeySlot::Ask,
        HotkeySlot::Translate,
    ]
    .into_iter()
    .find(|&other| other != slot && slot_binding(&cfg.hotkeys, other) == &binding);

    set_slot_binding(&mut cfg.hotkeys, slot, binding);
    if let Some(other) = owner {
        set_slot_binding(&mut cfg.hotkeys, other, previous);
    }
}

fn t(cx: &App, key: &str) -> SharedString {
    app_state(cx).read(cx).i18n.t(key).into()
}

pub fn render_settings(
    _state_entity: &Entity<AppState>,
    settings_state: &Entity<SettingsState>,
    cx: &mut App,
) -> impl IntoElement {
    let hotkey_err = app_state(cx).read(cx).hotkey_error.clone();

    div().size_full().child(
        Settings::new("yap-settings")
            .state(settings_state)
            .sidebar_width(px(200.))
            .with_group_variant(GroupBoxVariant::Outline)
            .page(shortcuts_page(cx, hotkey_err))
            .page(output_page(cx))
            .page(appearance_page(cx))
            .page(permissions_page(cx)),
    )
}

fn shortcuts_page(cx: &App, hotkey_err: Option<String>) -> SettingPage {
    let mut trigger = SettingGroup::new()
        .title(t(cx, "generalPane.triggerMode"))
        .item(SettingItem::new(
            t(cx, "generalPane.triggerMode"),
            SettingField::dropdown(
                vec![
                    ("hold".into(), t(cx, "settings.holdToTalk")),
                    ("toggle".into(), t(cx, "settings.toggleOnOff")),
                ],
                |cx| hotkey_mode_id(app_state(cx).read(cx).config.hotkey_mode).into(),
                |value, cx| {
                    if let Some(mode) = parse_hotkey_mode(value.as_ref()) {
                        update_app_config(cx, |cfg| cfg.hotkey_mode = mode);
                    }
                },
            )
            .default_value(SharedString::from(hotkey_mode_id(HotkeyMode::default()))),
        ));
    if let Some(err) = hotkey_err {
        trigger = trigger.item(SettingItem::render(move |_, _, _| {
            Tag::warning().child(err.clone())
        }));
    }

    SettingPage::new(t(cx, "settings.hotkey"))
        .icon(IconName::Settings2)
        .description(t(cx, "shortcuts.homeGuideHint"))
        .default_open(true)
        .group(trigger)
        .group(dictation_shortcut_group(cx))
        .group(ask_shortcut_group(cx))
        .group(translate_shortcut_group(cx))
        .group(SettingGroup::new().item(SettingItem::render(|_, _, cx| {
            let ent = app_state(cx);
            let label = t(cx, "shortcuts.restoreAllDefaults");
            Button::new("hotkeys-restore-all")
                .label(label)
                .small()
                .outline()
                .on_click(move |_, window, cx| {
                    ent.update(cx, |st, cx| {
                        st.config.hotkeys = HotkeyConfig::default();
                        st.save_config(cx, Some(window));
                        cx.notify();
                    });
                })
        })))
}

fn shortcut_preset_item(cx: &App, label_key: &str, slot: HotkeySlot) -> SettingItem {
    SettingItem::new(
        t(cx, label_key),
        SettingField::dropdown(
            hotkey_preset_options(),
            move |cx| {
                hotkey_preset_id(slot_binding(&app_state(cx).read(cx).config.hotkeys, slot)).into()
            },
            move |value, cx| {
                let Some(binding) = hotkey_preset_binding(value.as_ref()) else {
                    return;
                };
                update_app_config(cx, |cfg| assign_hotkey_preset(cfg, slot, binding));
            },
        ),
    )
}

fn dictation_shortcut_group(cx: &App) -> SettingGroup {
    SettingGroup::new()
        .title(t(cx, "shortcuts.dictateTitle"))
        .description(t(cx, "shortcuts.dictateDesc"))
        .item(shortcut_preset_item(
            cx,
            "shortcuts.dictationPreset",
            HotkeySlot::Dictation,
        ))
        .item(SettingItem::render(|_, _, cx| {
            shortcut_status_row(cx, "dictation", HotkeySlot::Dictation)
        }))
}

fn ask_shortcut_group(cx: &App) -> SettingGroup {
    SettingGroup::new()
        .title(t(cx, "shortcuts.askTitle"))
        .description(t(cx, "shortcuts.askDesc"))
        .item(shortcut_preset_item(
            cx,
            "shortcuts.askShortcut",
            HotkeySlot::Ask,
        ))
        .item(SettingItem::render(|_, _, cx| {
            shortcut_status_row(cx, "ask", HotkeySlot::Ask)
        }))
}

fn translate_shortcut_group(cx: &App) -> SettingGroup {
    SettingGroup::new()
        .title(t(cx, "shortcuts.translateTitle"))
        .description(t(cx, "shortcuts.translateDesc"))
        .item(shortcut_preset_item(
            cx,
            "shortcuts.translateShortcut",
            HotkeySlot::Translate,
        ))
        .item(SettingItem::render(|_, _, cx| {
            shortcut_status_row(cx, "translate", HotkeySlot::Translate)
        }))
}

fn default_binding_for(slot: HotkeySlot) -> ShortcutBinding {
    let defaults = HotkeyConfig::default();
    slot_binding(&defaults, slot).clone()
}

fn shortcut_status_row(cx: &App, id: &'static str, slot: HotkeySlot) -> impl IntoElement {
    let theme = cx.theme().clone();
    let ent = app_state(cx);
    let cfg = ent.read(cx).config.clone();
    let combo = slot_binding(&cfg.hotkeys, slot).format_combo();
    let default_binding = default_binding_for(slot);
    let is_default = slot_binding(&cfg.hotkeys, slot) == &default_binding;
    let current_label = t(cx, "shortcuts.currentCombo");
    let restore_label = t(cx, "shortcuts.restoreDefault");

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
                .child(muted_label(current_label, &theme))
                .child(keycap_row(&combo, &theme)),
        )
        .child(
            Button::new(format!("{id}-restore"))
                .label(restore_label)
                .small()
                .outline()
                .selected(is_default)
                .on_click(move |_, window, cx| {
                    ent.update(cx, |st, cx| {
                        assign_hotkey_preset(&mut st.config, slot, default_binding.clone());
                        st.save_config(cx, Some(window));
                        cx.notify();
                    });
                }),
        )
}

fn output_page(cx: &App) -> SettingPage {
    let devices = app_state(cx).read(cx).engine.list_microphones();
    let mic_default = t(cx, "settings.micSystemDefault");
    let mic_unavailable = t(cx, "settings.micUnavailableShort");
    let selected = app_state(cx).read(cx).config.microphone_device.clone();
    let mut mic_options = vec![("".into(), mic_default.clone())];
    for device in &devices {
        let title = if device.is_default {
            format!("{} ({})", device.name, mic_default)
        } else {
            device.name.clone()
        };
        mic_options.push((device.name.clone().into(), title.into()));
    }
    if let Some(name) = selected.as_ref() {
        if !name.is_empty()
            && !mic_options
                .iter()
                .any(|(id, _): &(SharedString, SharedString)| id.as_ref() == name)
        {
            mic_options.push((
                name.clone().into(),
                format!("{name} ({mic_unavailable})").into(),
            ));
        }
    }
    let mic_missing = selected
        .as_ref()
        .is_some_and(|name| !devices.iter().any(|m| &m.name == name));

    let mut target_options = vec![(TARGET_LANG_OFF.into(), t(cx, "settings.doNotTranslate"))];
    for lang in ["en", "ko", "ja", "zh-Hans", "es", "fr", "de"] {
        target_options.push((lang.into(), lang.into()));
    }

    SettingPage::new(t(cx, "settings.outputAndRecording"))
        .icon(IconName::Mic)
        .group(
            SettingGroup::new()
                .title(t(cx, "settings.outputStrategy"))
                .item(SettingItem::new(
                    t(cx, "settings.outputStrategy"),
                    SettingField::dropdown(
                        vec![
                            ("auto".into(), t(cx, "settings.autoKeyboard")),
                            ("clipboard".into(), t(cx, "settings.clipboardPaste")),
                            ("copy".into(), t(cx, "settings.copyOnly")),
                        ],
                        |cx| output_mode_id(app_state(cx).read(cx).config.output_mode).into(),
                        |value, cx| {
                            if let Some(mode) = parse_output_mode(value.as_ref()) {
                                update_app_config(cx, |cfg| cfg.output_mode = mode);
                            }
                        },
                    )
                    .default_value(SharedString::from(output_mode_id(OutputMode::default()))),
                ))
                .item(SettingItem::new(
                    t(cx, "settings.selectedTextContext"),
                    SettingField::switch(
                        |cx| app_state(cx).read(cx).config.selected_text_context_enabled,
                        |checked, cx| {
                            update_app_config(cx, |cfg| {
                                cfg.selected_text_context_enabled = checked;
                            });
                        },
                    )
                    .default_value(true),
                ))
                .item(SettingItem::new(
                    t(cx, "settings.hideCapsuleWhenIdle"),
                    SettingField::switch(
                        |cx| app_state(cx).read(cx).config.capsule_auto_hide,
                        |checked, cx| {
                            update_app_config(cx, |cfg| cfg.capsule_auto_hide = checked);
                        },
                    )
                    .default_value(true),
                ))
                .item(SettingItem::new(
                    t(cx, "settings.targetLanguage"),
                    SettingField::scrollable_dropdown(
                        target_options,
                        |cx| {
                            let cfg = &app_state(cx).read(cx).config;
                            target_lang_id(cfg.translate_enabled, &cfg.target_lang).into()
                        },
                        |value, cx| {
                            update_app_config(cx, |cfg| {
                                if value.is_empty() {
                                    cfg.translate_enabled = false;
                                } else {
                                    cfg.translate_enabled = true;
                                    cfg.target_lang = value.to_string();
                                }
                            });
                        },
                    ),
                )),
        )
        .group({
            let mut group = SettingGroup::new()
                .title(t(cx, "settings.microphone"))
                .item(SettingItem::new(
                    t(cx, "settings.microphone"),
                    SettingField::scrollable_dropdown(
                        mic_options,
                        |cx| {
                            app_state(cx)
                                .read(cx)
                                .config
                                .microphone_device
                                .clone()
                                .unwrap_or_default()
                                .into()
                        },
                        |value, cx| {
                            update_app_config(cx, |cfg| {
                                cfg.microphone_device = if value.is_empty() {
                                    None
                                } else {
                                    Some(value.to_string())
                                };
                            });
                        },
                    ),
                ));
            if mic_missing {
                let label = t(cx, "settings.micUnavailable");
                group = group.item(SettingItem::render(move |_, _, _| {
                    Tag::warning().child(label.clone())
                }));
            }
            group
        })
}

fn appearance_page(cx: &App) -> SettingPage {
    SettingPage::new(t(cx, "settings.appearanceAndLanguage"))
        .icon(IconName::Palette)
        .group(
            SettingGroup::new()
                .item(SettingItem::new(
                    t(cx, "settings.themeLabel"),
                    SettingField::dropdown(
                        vec![
                            ("system".into(), t(cx, "generalPane.appearanceSystem")),
                            ("light".into(), t(cx, "generalPane.appearanceLight")),
                            ("dark".into(), t(cx, "generalPane.appearanceDark")),
                        ],
                        |cx| theme_pref_id(app_state(cx).read(cx).config.theme).into(),
                        |value, cx| {
                            if let Some(pref) = parse_theme_pref(value.as_ref()) {
                                update_app_config(cx, |cfg| cfg.theme = pref);
                            }
                        },
                    )
                    .default_value(SharedString::from(theme_pref_id(
                        ThemePreference::default(),
                    ))),
                ))
                .item(SettingItem::new(
                    t(cx, "settings.uiLanguageLabel"),
                    SettingField::dropdown(
                        vec![
                            ("ko".into(), "한국어".into()),
                            ("en".into(), "English".into()),
                        ],
                        |cx| app_state(cx).read(cx).config.ui_language.clone().into(),
                        |value, cx| {
                            update_app_config(cx, |cfg| {
                                cfg.ui_language = value.to_string();
                            });
                        },
                    )
                    .default_value(SharedString::from("ko")),
                )),
        )
}

fn permissions_page(cx: &App) -> SettingPage {
    let ax_ok = is_accessibility_trusted();
    let input_ok = is_input_monitoring_granted();
    let speech_ready = app_state(cx).read(cx).engine.apple_speech_status().ready;

    SettingPage::new(t(cx, "settings.macosPermissions"))
        .icon(IconName::CircleAlert)
        .group(
            SettingGroup::new()
                .item(permission_row(
                    cx,
                    "perm-ax",
                    t(cx, "settings.accessibilityLabel"),
                    ax_ok,
                    true,
                    |ent, cx| {
                        let _ = request_accessibility_permission();
                        ent.read(cx).engine.retry_native_hotkeys();
                        ent.update(cx, |st, cx| {
                            st.hotkey_error = st.engine.hotkey_error();
                            cx.notify();
                        });
                    },
                ))
                .item(permission_row(
                    cx,
                    "perm-input",
                    t(cx, "settings.inputMonitoring"),
                    input_ok,
                    true,
                    |ent, cx| {
                        let _ = request_input_monitoring_permission();
                        ent.read(cx).engine.retry_native_hotkeys();
                        ent.update(cx, |st, cx| {
                            st.hotkey_error = st.engine.hotkey_error();
                            cx.notify();
                        });
                    },
                ))
                .item(permission_row(
                    cx,
                    "perm-mic",
                    t(cx, "settings.microphoneAccess"),
                    true,
                    false,
                    |_, _| open_microphone_settings(),
                ))
                .item(permission_row(
                    cx,
                    "perm-speech",
                    t(cx, "settings.appleSpeechLabel"),
                    speech_ready,
                    false,
                    |_, _| open_speech_recognition_settings(),
                )),
        )
        .group(SettingGroup::new().item(SettingItem::render(|_, _, cx| {
            let theme = cx.theme().clone();
            let hint = t(cx, "settings.permissionSigningHint");
            let copy_label = t(cx, "settings.copyResetCommand");
            v_flex()
                .w_full()
                .min_w_0()
                .gap_2()
                .child(muted_label(hint, &theme).w_full().min_w_0())
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .p_2()
                        .rounded_md()
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_family(".AppleSystemUIFontMonospaced")
                                .text_color(theme.foreground)
                                .child(TCC_RESET_COMMAND),
                        )
                        .child(
                            Button::new("copy-tcc-reset-command")
                                .icon(IconName::Copy)
                                .tooltip(copy_label.clone())
                                .accessibility_label(copy_label)
                                .small()
                                .ghost()
                                .on_click(|_, _, _| {
                                    let _ = copy_to_clipboard(TCC_RESET_COMMAND);
                                }),
                        ),
                )
        })))
}

fn permission_row(
    cx: &App,
    id: &'static str,
    label: SharedString,
    ok: bool,
    show_status: bool,
    on_open: impl Fn(Entity<AppState>, &mut App) + 'static,
) -> SettingItem {
    let granted = t(cx, "settings.accessibilityGranted");
    let not_granted = t(cx, "settings.notGranted");
    let ready = t(cx, "onboarding.permissions.status.ready");
    let check = t(cx, "settings.checkSettings");
    let open_label = t(cx, "capsule.alerts.openSystemSettings");
    let status_ok_label = if id == "perm-speech" { ready } else { granted };
    let status_bad_label = if id == "perm-speech" {
        check
    } else {
        not_granted
    };
    let on_open = Rc::new(on_open);

    SettingItem::render(move |_, _, cx| {
        let ent = app_state(cx);
        let on_open = Rc::clone(&on_open);
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().child(label.clone()))
                    .when(show_status, |el| {
                        el.child(if ok {
                            Tag::success().child(status_ok_label.clone())
                        } else {
                            Tag::warning().child(status_bad_label.clone())
                        })
                    })
                    .when(!show_status && id == "perm-speech", |el| {
                        el.child(if ok {
                            Tag::success().child(status_ok_label.clone())
                        } else {
                            Tag::secondary().child(status_bad_label.clone())
                        })
                    }),
            )
            .child(
                Button::new(id)
                    .label(open_label.clone())
                    .small()
                    .outline()
                    .on_click(move |_, _, cx| on_open(ent.clone(), cx)),
            )
    })
}

#[cfg(test)]
mod tests {
    use super::{
        assign_hotkey_preset, hotkey_preset_binding, hotkey_preset_id, HotkeySlot,
        HOTKEY_PRESET_FN, HOTKEY_PRESET_FN_LEFT_SHIFT, HOTKEY_PRESET_FN_SPACE,
        HOTKEY_PRESET_OPT_LEFT_SHIFT, HOTKEY_PRESET_OPT_SPACE,
    };
    use yap_core::config::AppConfig;
    use yap_scenes::shortcut_rules::ShortcutBinding;

    #[test]
    fn hotkey_preset_id_maps_supported_bindings() {
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec![], "Fn")),
            HOTKEY_PRESET_FN
        );
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec!["Fn".into()], "Space")),
            HOTKEY_PRESET_FN_SPACE
        );
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec!["Fn".into()], "LeftShift")),
            HOTKEY_PRESET_FN_LEFT_SHIFT
        );
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec!["Option".into()], "Space")),
            HOTKEY_PRESET_OPT_SPACE
        );
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec!["Option".into()], "LeftShift")),
            HOTKEY_PRESET_OPT_LEFT_SHIFT
        );
        assert_eq!(
            hotkey_preset_id(&ShortcutBinding::new(vec!["Command".into()], "K")),
            ""
        );
    }

    #[test]
    fn assign_hotkey_preset_swaps_on_conflict() {
        let mut cfg = AppConfig::default();
        let ask_before = cfg.hotkeys.ask.clone();
        let fn_binding = hotkey_preset_binding(HOTKEY_PRESET_FN).expect("fn preset");

        assign_hotkey_preset(&mut cfg, HotkeySlot::Ask, fn_binding.clone());

        assert_eq!(cfg.hotkeys.ask, fn_binding);
        assert_eq!(cfg.hotkeys.dictation, ask_before);
    }
}

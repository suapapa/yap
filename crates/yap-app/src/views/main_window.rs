use crate::state::{ActiveTab, AppState};
use crate::views::about::render_about;
use crate::views::dictionary::{render_dictionary, DictionaryInputs};
use crate::views::history::render_history;
use crate::views::home::render_home;
use crate::views::models::{render_models, ModelsViewInputs, SttLanguageItem};
use crate::views::personalization::{
    parse_polish_style, render_personalization, PersonalizationInputs,
};
use crate::views::settings::{
    parse_hotkey_mode, parse_output_mode, parse_theme_pref, render_settings, SettingsInputs,
    DICTATION_PRESET_FN, DICTATION_PRESET_OPT_SPACE, TARGET_LANG_OFF,
};
use crate::views::ui::{eid, muted_label, ChoiceItem};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{SearchableVec, SelectEvent};
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme as _, InteractiveElementExt as _, Selectable as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::events::PipelineState;
use yap_core::stt::config::normalize_stt_language;
use yap_scenes::i18n::Language;
use yap_scenes::shortcut_rules::ShortcutBinding;

const SIDEBAR_WIDTH: Pixels = px(220.);
#[cfg(target_os = "macos")]
const SIDEBAR_TITLEBAR_HEIGHT: Pixels = px(42.);
#[cfg(not(target_os = "macos"))]
const SIDEBAR_TITLEBAR_HEIGHT: Pixels = px(12.);
#[cfg(target_os = "macos")]
const CONTENT_TITLEBAR_HEIGHT: Pixels = px(34.);
#[cfg(not(target_os = "macos"))]
const CONTENT_TITLEBAR_HEIGHT: Pixels = px(0.);

pub struct MainWindowView {
    pub state: Entity<AppState>,
    models_inputs: ModelsViewInputs,
    settings_inputs: SettingsInputs,
    history_search: Entity<InputState>,
    personalization_inputs: PersonalizationInputs,
    dictionary_inputs: DictionaryInputs,
    last_ui_language: Language,
    last_installed_apps_gen: u64,
    active_drag_strip: Option<&'static str>,
}

impl MainWindowView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (last_ui_language, last_installed_apps_gen) = {
            let s = state.read(cx);
            (s.i18n.language(), s.installed_apps_gen)
        };
        let history_placeholder = state.read(cx).i18n.t("history.searchPlaceholder");
        let models_inputs = ModelsViewInputs::new(&state, window, cx);
        let settings_inputs = SettingsInputs::new(&state, window, cx);
        let personalization_inputs = PersonalizationInputs::new(&state, window, cx);
        let dictionary_inputs = DictionaryInputs::new(&state, window, cx);
        let history_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(history_placeholder));

        cx.subscribe_in(
            &models_inputs.stt_language,
            window,
            |this, _, event: &SelectEvent<SearchableVec<SttLanguageItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                let next_lang = value
                    .as_deref()
                    .and_then(|code| normalize_stt_language(Some(code)));
                this.state.update(cx, |st, cx| {
                    if st.config.stt_language != next_lang {
                        st.config.stt_language = next_lang;
                        st.stt_test_status = None;
                        st.save_config(cx, Some(window));
                        cx.notify();
                    }
                });
            },
        )
        .detach();

        cx.subscribe_in(
            &models_inputs.stt_provider,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(pid) = value.as_deref() {
                    this.models_inputs
                        .apply_stt_provider(&this.state, pid, window, cx);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &models_inputs.llm_provider,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(pid) = value.as_deref() {
                    this.models_inputs
                        .apply_llm_provider(&this.state, pid, window, cx);
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.microphone,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                let next = value.as_ref().filter(|id| !id.is_empty()).cloned();
                this.state.update(cx, |st, cx| {
                    if st.config.microphone_device != next {
                        st.config.microphone_device = next;
                        st.save_config(cx, Some(window));
                        cx.notify();
                    }
                });
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.hotkey_mode,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(mode) = value.as_deref().and_then(parse_hotkey_mode) {
                    this.state.update(cx, |st, cx| {
                        if st.config.hotkey_mode != mode {
                            st.config.hotkey_mode = mode;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.dictation_preset,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                let binding = match value.as_deref() {
                    Some(DICTATION_PRESET_FN) => Some(ShortcutBinding::new(vec![], "Fn")),
                    Some(DICTATION_PRESET_OPT_SPACE) => {
                        Some(ShortcutBinding::new(vec!["Option".into()], "Space"))
                    }
                    _ => None,
                };
                if let Some(binding) = binding {
                    this.state.update(cx, |st, cx| {
                        if st.config.hotkeys.dictation != binding {
                            st.config.hotkeys.dictation = binding;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.output_mode,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(mode) = value.as_deref().and_then(parse_output_mode) {
                    this.state.update(cx, |st, cx| {
                        if st.config.output_mode != mode {
                            st.config.output_mode = mode;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.target_lang,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                let id = value.as_deref().unwrap_or(TARGET_LANG_OFF);
                this.state.update(cx, |st, cx| {
                    if id.is_empty() {
                        if st.config.translate_enabled {
                            st.config.translate_enabled = false;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    } else if !st.config.translate_enabled || st.config.target_lang != id {
                        st.config.translate_enabled = true;
                        st.config.target_lang = id.to_string();
                        st.save_config(cx, Some(window));
                        cx.notify();
                    }
                });
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.theme,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(pref) = value.as_deref().and_then(parse_theme_pref) {
                    this.state.update(cx, |st, cx| {
                        if st.config.theme != pref {
                            st.config.theme = pref;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &settings_inputs.ui_language,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(code) = value.as_deref() {
                    this.state.update(cx, |st, cx| {
                        if st.config.ui_language != code {
                            st.config.ui_language = code.to_string();
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &personalization_inputs.polish_style,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(style) = value.as_deref().and_then(parse_polish_style) {
                    this.state.update(cx, |st, cx| {
                        if st.config.personalization.polish_style != style {
                            st.config.personalization.polish_style = style;
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.subscribe_in(
            &personalization_inputs.active_scene,
            window,
            |this, _, event: &SelectEvent<SearchableVec<ChoiceItem>>, window, cx| {
                let SelectEvent::Confirm(value) = event;
                if let Some(scene_id) = value.as_deref() {
                    this.state.update(cx, |st, cx| {
                        if st.config.personalization.active_scene_id != scene_id {
                            st.config.personalization.active_scene_id = scene_id.to_string();
                            st.save_config(cx, Some(window));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();

        cx.observe_in(&state, window, |this, state, window, cx| {
            let (
                ui_lang,
                auto_label,
                stt_lang,
                local_suffix,
                stt_provider,
                llm_provider,
                installed_apps_gen,
            ) = {
                let s = state.read(cx);
                (
                    s.i18n.language(),
                    s.i18n.t("settings.autoDetect"),
                    s.config.stt_language.clone(),
                    s.i18n.t("modelsPage.localSuffix"),
                    s.config.stt_provider.clone(),
                    s.config.llm_provider.clone(),
                    s.installed_apps_gen,
                )
            };
            let ui_lang_changed = this.last_ui_language != ui_lang;
            if ui_lang_changed {
                this.last_ui_language = ui_lang;
            }
            let refresh_apps = this.last_installed_apps_gen != installed_apps_gen;
            if refresh_apps {
                this.last_installed_apps_gen = installed_apps_gen;
            }
            this.models_inputs.sync_stt_language(
                &auto_label,
                stt_lang.as_deref(),
                ui_lang_changed,
                window,
                cx,
            );
            this.models_inputs.sync_providers(
                &local_suffix,
                &stt_provider,
                &llm_provider,
                ui_lang_changed,
                window,
                cx,
            );
            this.settings_inputs
                .sync_from_config(&this.state, ui_lang_changed, window, cx);
            this.personalization_inputs.sync_from_config(
                &this.state,
                ui_lang_changed,
                refresh_apps,
                window,
                cx,
            );
            cx.notify();
        })
        .detach();

        Self {
            state,
            models_inputs,
            settings_inputs,
            history_search,
            personalization_inputs,
            dictionary_inputs,
            last_ui_language,
            last_installed_apps_gen,
            active_drag_strip: None,
        }
    }

    fn render_titlebar_drag_strip(
        &self,
        id: &'static str,
        height: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w_full()
            .h(height)
            .flex_shrink_0()
            .window_control_area(WindowControlArea::Drag)
            .on_double_click(|_, window, _| {
                #[cfg(target_os = "macos")]
                window.titlebar_double_click();
                #[cfg(not(target_os = "macos"))]
                window.zoom_window();
            })
            .on_mouse_down_out(cx.listener(move |this, _, _, _| {
                if this.active_drag_strip == Some(id) {
                    this.active_drag_strip = None;
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, _| {
                    this.active_drag_strip = (!window.default_prevented()).then_some(id);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| {
                    if this.active_drag_strip == Some(id) {
                        this.active_drag_strip = None;
                    }
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                    if this.active_drag_strip != Some(id) {
                        return;
                    }
                    if event.pressed_button != Some(MouseButton::Left) {
                        this.active_drag_strip = None;
                        return;
                    }
                    this.active_drag_strip = None;
                    gpui_kit::base::TextSelection::end(window, cx);
                    cx.stop_active_drag(window);
                    window.start_window_move();
                }),
            )
    }
}

impl Render for MainWindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_fullscreen = window.is_fullscreen();
        let s = self.state.read(cx);
        let active_tab = s.active_tab;
        let pipeline_state = s.pipeline_state;
        let stt_name = s.config.stt_provider.clone();
        let stt_summary = match normalize_stt_language(s.config.stt_language.as_deref()) {
            Some(lang) => format!("STT: {stt_name} ({lang})"),
            None => format!("STT: {stt_name}"),
        };
        let llm_name = s.config.llm_provider.clone();

        let nav_items = [
            (ActiveTab::Home, s.i18n.t("nav.home")),
            (ActiveTab::Models, s.i18n.t("nav.models")),
            (ActiveTab::History, s.i18n.t("nav.history")),
            (ActiveTab::Personalization, s.i18n.t("nav.personalization")),
            (ActiveTab::Dictionary, s.i18n.t("nav.dictionary")),
            (ActiveTab::Settings, s.i18n.t("nav.settings")),
            (ActiveTab::About, s.i18n.t("nav.about")),
        ];

        h_flex()
            .size_full()
            .overflow_hidden()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                v_flex()
                    .id("main-sidebar")
                    .w(SIDEBAR_WIDTH)
                    .min_w(SIDEBAR_WIDTH)
                    .max_w(SIDEBAR_WIDTH)
                    .flex_none()
                    .h_full()
                    .overflow_hidden()
                    .bg(theme.sidebar)
                    .border_r_1()
                    .border_color(theme.border)
                    .when(!is_fullscreen, |el| {
                        el.child(self.render_titlebar_drag_strip(
                            "sidebar-titlebar-drag",
                            SIDEBAR_TITLEBAR_HEIGHT,
                            cx,
                        ))
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .px_3()
                            .pb_3()
                            .when(is_fullscreen, |el| el.pt_3())
                            .justify_between()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .w_full()
                                    .children(nav_items.into_iter().map(|(tab, label)| {
                                        let selected = active_tab == tab;
                                        let ent = self.state.clone();
                                        Button::new(eid("nav", tab as usize))
                                            .label(label)
                                            .w_full()
                                            .selected(selected)
                                            .ghost()
                                            .on_click(move |_, _, cx| {
                                                ent.update(cx, |st, cx| {
                                                    st.active_tab = tab;
                                                    st.refresh_data();
                                                    cx.notify();
                                                });
                                            })
                                    })),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .p_3()
                                    .rounded_md()
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .child(
                                        v_flex()
                                            .gap_1()
                                            .w_full()
                                            .min_w_0()
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .w(px(8.))
                                                            .h(px(8.))
                                                            .flex_shrink_0()
                                                            .rounded_full()
                                                            .bg(
                                                                if pipeline_state
                                                                    == PipelineState::Idle
                                                                {
                                                                    theme.success
                                                                } else {
                                                                    theme.primary
                                                                },
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(format!("{pipeline_state:?}")),
                                                    ),
                                            )
                                            .child(
                                                muted_label(stt_summary, &theme).w_full().min_w_0(),
                                            )
                                            .child(
                                                muted_label(format!("LLM: {llm_name}"), &theme)
                                                    .w_full()
                                                    .min_w_0(),
                                            ),
                                    ),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .bg(theme.background)
                    .when(!is_fullscreen, |el| {
                        el.child(self.render_titlebar_drag_strip(
                            "content-titlebar-drag",
                            CONTENT_TITLEBAR_HEIGHT,
                            cx,
                        ))
                    })
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(
                                v_flex()
                                    .id("main-scroll-area")
                                    .size_full()
                                    .min_w_0()
                                    .overflow_y_scrollbar()
                                    .px_6()
                                    .pb_6()
                                    .when(is_fullscreen, |el| el.pt_6())
                                    .when(!is_fullscreen, |el| el.pt_2())
                                    .child(match active_tab {
                                        ActiveTab::Home => {
                                            render_home(&self.state, cx).into_any_element()
                                        }
                                        ActiveTab::Models => {
                                            render_models(&self.state, &self.models_inputs, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::History => {
                                            render_history(&self.state, &self.history_search, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::Personalization => render_personalization(
                                            &self.state,
                                            &self.personalization_inputs,
                                            cx,
                                        )
                                        .into_any_element(),
                                        ActiveTab::Dictionary => render_dictionary(
                                            &self.state,
                                            &self.dictionary_inputs,
                                            cx,
                                        )
                                        .into_any_element(),
                                        ActiveTab::Settings => {
                                            render_settings(&self.state, &self.settings_inputs, cx)
                                                .into_any_element()
                                        }
                                        ActiveTab::About => {
                                            render_about(&self.state, cx).into_any_element()
                                        }
                                    }),
                            ),
                    ),
            )
    }
}

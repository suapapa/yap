use crate::state::{AppState, ModelsSubTab};
use crate::views::ui::{card_box, eid, muted_label};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{SearchableVec, Select, SelectItem, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme as _, IndexPath, Selectable as _, Sizable as _, Theme,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::config::{LLM_PRESETS, STT_PRESETS};
use yap_core::llm::provider_requires_api_key;
use yap_core::stt::config::{
    normalize_stt_language, stt_provider_requires_api_key, STT_LANGUAGE_PRESETS,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SttLanguageItem {
    /// ISO-639-1 code (`""` represents Auto Detect / `None`).
    pub code: String,
    pub title: SharedString,
    search_text: String,
}

impl SelectItem for SttLanguageItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.code
    }

    fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || self.search_text.contains(&q)
    }
}

pub fn selected_stt_language_code(stt_language: Option<&str>) -> String {
    match normalize_stt_language(stt_language) {
        Some(code) => STT_LANGUAGE_PRESETS
            .iter()
            .find(|preset| !preset.code.is_empty() && preset.code.eq_ignore_ascii_case(&code))
            .map(|preset| preset.code.to_string())
            .unwrap_or(code),
        None => String::new(),
    }
}

pub fn build_stt_language_items(
    auto_label: &str,
    current_code: Option<&str>,
) -> Vec<SttLanguageItem> {
    let mut items: Vec<SttLanguageItem> = STT_LANGUAGE_PRESETS
        .iter()
        .map(|preset| {
            if preset.code.is_empty() {
                SttLanguageItem {
                    code: String::new(),
                    title: format!("{auto_label} (auto)").into(),
                    search_text: format!(
                        "{} auto detect multi 자동 감지",
                        auto_label.to_lowercase()
                    ),
                }
            } else {
                let title = if preset.native_label == preset.english_label {
                    format!("{} ({})", preset.native_label, preset.code)
                } else {
                    format!(
                        "{} · {} ({})",
                        preset.native_label, preset.english_label, preset.code
                    )
                };
                let search_text = format!(
                    "{} {} {}",
                    preset.native_label.to_lowercase(),
                    preset.english_label.to_lowercase(),
                    preset.code
                );
                SttLanguageItem {
                    code: preset.code.to_string(),
                    title: title.into(),
                    search_text,
                }
            }
        })
        .collect();

    let resolved = selected_stt_language_code(current_code);
    if !resolved.is_empty() && !items.iter().any(|item| item.code == resolved) {
        items.push(SttLanguageItem {
            title: format!("{resolved} (custom)").into(),
            search_text: resolved.to_lowercase(),
            code: resolved,
        });
    }

    items
}

pub struct ModelsViewInputs {
    pub stt_url: Entity<InputState>,
    pub stt_model: Entity<InputState>,
    pub stt_key: Entity<InputState>,
    pub stt_language: Entity<SelectState<SearchableVec<SttLanguageItem>>>,
    pub llm_url: Entity<InputState>,
    pub llm_model: Entity<InputState>,
    pub llm_key: Entity<InputState>,
}

impl ModelsViewInputs {
    pub fn new(state_entity: &Entity<AppState>, window: &mut Window, cx: &mut App) -> Self {
        let (cfg, auto_label, stt_key_val, llm_key_val, stt_key_ph, llm_key_ph) = {
            let s = state_entity.read(cx);
            (
                s.config.clone(),
                s.i18n.t("settings.autoDetect"),
                s.engine
                    .creds
                    .get_stt_key(&s.config.stt_provider)
                    .unwrap_or_default(),
                s.engine
                    .creds
                    .get_llm_key(&s.config.llm_provider)
                    .unwrap_or_default(),
                s.i18n.t("modelsPage.apiKeyOptionalLocal"),
                s.i18n.t("modelsPage.apiKeyOptionalOllama"),
            )
        };

        let stt_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://localhost:8000/v1")
                .default_value(&cfg.custom_whisper_base_url)
        });
        let stt_model = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Systran/faster-whisper-large-v3")
                .default_value(&cfg.custom_whisper_model)
        });
        let stt_key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(stt_key_ph)
                .masked(true)
                .default_value(&stt_key_val)
        });
        let selected_lang = selected_stt_language_code(cfg.stt_language.as_deref());
        let lang_items = build_stt_language_items(&auto_label, cfg.stt_language.as_deref());
        let selected_ix = lang_items
            .iter()
            .position(|item| item.code == selected_lang)
            .map(IndexPath::new);
        let stt_language = cx.new(|cx| {
            SelectState::new(SearchableVec::new(lang_items), selected_ix, window, cx)
                .searchable(true)
        });
        let llm_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("http://localhost:11434/v1")
                .default_value(&cfg.llm_base_url)
        });
        let llm_model = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("qwen2.5:7b")
                .default_value(&cfg.llm_model)
        });
        let llm_key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(llm_key_ph)
                .masked(true)
                .default_value(&llm_key_val)
        });

        Self {
            stt_url,
            stt_model,
            stt_key,
            stt_language,
            llm_url,
            llm_model,
            llm_key,
        }
    }

    pub fn sync_stt_language(
        &self,
        auto_label: &str,
        stt_language: Option<&str>,
        ui_lang_changed: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let expected_code = selected_stt_language_code(stt_language);
        let current_selected = self
            .stt_language
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or_default();

        if ui_lang_changed {
            let items = build_stt_language_items(auto_label, stt_language);
            self.stt_language.update(cx, |sel, cx| {
                sel.set_items(SearchableVec::new(items), window, cx);
                sel.set_selected_value(&expected_code, window, cx);
            });
        } else if current_selected != expected_code {
            self.stt_language.update(cx, |sel, cx| {
                sel.set_selected_value(&expected_code, window, cx);
                if sel.selected_value().map(String::as_str) != Some(expected_code.as_str()) {
                    let items = build_stt_language_items(auto_label, stt_language);
                    sel.set_items(SearchableVec::new(items), window, cx);
                    sel.set_selected_value(&expected_code, window, cx);
                }
            });
        }
    }
}

pub fn render_models(
    state_entity: &Entity<AppState>,
    inputs: &ModelsViewInputs,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (active_tab, title, stt_tab, llm_tab) = {
        let s = state_entity.read(cx);
        (
            s.models_tab,
            s.i18n.t("modelsPage.title"),
            s.i18n.t("modelsPage.sttTab"),
            s.i18n.t("modelsPage.llmTab"),
        )
    };
    let selected_idx = match active_tab {
        ModelsSubTab::Stt => 0,
        ModelsSubTab::Llm => 1,
    };

    v_flex()
        .gap_5()
        .w_full()
        .min_w_0()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .flex_wrap()
                .gap_3()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(title),
                )
                .child({
                    let ent = state_entity.clone();
                    TabBar::new("models-subtabs")
                        .segmented()
                        .selected_index(selected_idx)
                        .on_click(move |ix, _, cx| {
                            ent.update(cx, |st, cx| {
                                st.models_tab = if *ix == 0 {
                                    ModelsSubTab::Stt
                                } else {
                                    ModelsSubTab::Llm
                                };
                                cx.notify();
                            });
                        })
                        .child(Tab::new().label(stt_tab))
                        .child(Tab::new().label(llm_tab))
                }),
        )
        .child(if active_tab == ModelsSubTab::Stt {
            render_stt_tab(state_entity, inputs, &theme, cx).into_any_element()
        } else {
            render_llm_tab(state_entity, inputs, &theme, cx).into_any_element()
        })
}

fn render_stt_tab(
    state_entity: &Entity<AppState>,
    inputs: &ModelsViewInputs,
    theme: &Theme,
    cx: &mut App,
) -> impl IntoElement {
    let s = state_entity.read(cx);
    let current = s.config.stt_provider.clone();
    let selected_lang_code = selected_stt_language_code(s.config.stt_language.as_deref());
    let needs_key = stt_provider_requires_api_key(&current);
    let test_status = s.stt_test_status.clone();
    let apple_avail = (current == "apple-speech").then(|| s.engine.apple_speech_status());
    let input_lang_label = s.i18n.t("modelsPage.inputLanguage");
    let input_lang_search = s.i18n.t("modelsPage.inputLanguageSearch");
    let input_lang_hint = s.i18n.t("modelsPage.inputLanguageHint");
    let auto_detect_label = s.i18n.t("settings.autoDetect");
    let select_stt = s.i18n.t("modelsPage.selectStt");
    let local_suffix = s.i18n.t("modelsPage.localSuffix");
    let ready_label = s.i18n.t("modelsPage.ready");
    let needs_setup_label = s.i18n.t("modelsPage.needsSetup");
    let quick_presets = s.i18n.t("modelsPage.quickLocalPresets");
    let base_url_label = s.i18n.t("settings.baseUrl");
    let model_label = s.i18n.t("settings.model");
    let api_key_label = if needs_key {
        s.i18n.t("modelsPage.apiKeyKeychain")
    } else {
        s.i18n.t("modelsPage.apiKeyOptionalLocal")
    };
    let save_stt = s.i18n.t("modelsPage.saveStt");
    let test_connection = s.i18n.t("onboarding.stt.testButton");
    let quick_languages = [
        ("", auto_detect_label),
        ("ko", "한국어".to_string()),
        ("en", "English".to_string()),
        ("ja", "日本語".to_string()),
        ("zh", "中文".to_string()),
    ];

    v_flex()
        .gap_4()
        .w_full()
        .child(
            card_box(theme).child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(select_stt),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(STT_PRESETS.iter().map(|preset| {
                                let selected = current == preset.id;
                                let ent = state_entity.clone();
                                let stt_url = inputs.stt_url.clone();
                                let stt_model = inputs.stt_model.clone();
                                let stt_key = inputs.stt_key.clone();
                                let pid = preset.id;
                                let label = if preset.is_local {
                                    format!("{} {}", preset.label, local_suffix)
                                } else {
                                    preset.label.to_string()
                                };
                                Button::new(eid("stt-preset", pid))
                                    .label(label)
                                    .small()
                                    .selected(selected)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        let key_val = ent
                                            .read(cx)
                                            .engine
                                            .creds
                                            .get_stt_key(pid)
                                            .unwrap_or_default();
                                        stt_key.update(cx, |inp, cx| {
                                            inp.set_value(&key_val, window, cx)
                                        });
                                        if pid == "custom-whisper" {
                                            let (url, mdl) = {
                                                let cfg = &ent.read(cx).config;
                                                (
                                                    cfg.custom_whisper_base_url.clone(),
                                                    cfg.custom_whisper_model.clone(),
                                                )
                                            };
                                            stt_url.update(cx, |inp, cx| {
                                                inp.set_value(&url, window, cx)
                                            });
                                            stt_model.update(cx, |inp, cx| {
                                                inp.set_value(&mdl, window, cx)
                                            });
                                        }
                                        ent.update(cx, |st, cx| {
                                            st.config.stt_provider = pid.to_string();
                                            st.stt_test_status = None;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })),
                    ),
            ),
        )
        .child(
            card_box(theme).child(
                v_flex()
                    .gap_3()
                    .when_some(apple_avail, |el, avail| {
                        el.child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(if avail.ready {
                                    Tag::success().child(ready_label.clone())
                                } else {
                                    Tag::warning().child(needs_setup_label.clone())
                                })
                                .child(muted_label(
                                    avail.issue_message.unwrap_or_else(|| match avail.locale {
                                        Some(loc) => {
                                            format!("macOS SFSpeechRecognizer available ({loc})")
                                        }
                                        None => "macOS SFSpeechRecognizer available".into(),
                                    }),
                                    theme,
                                )),
                        )
                    })
                    .when(current == "custom-whisper", |el| {
                        let u = inputs.stt_url.clone();
                        let m = inputs.stt_model.clone();
                        el.child(
                            h_flex()
                                .flex_wrap()
                                .gap_2()
                                .child(muted_label(quick_presets, theme))
                                .child(
                                    Button::new("preset-whispercpp")
                                        .label("whisper.cpp (:8080)")
                                        .small()
                                        .ghost()
                                        .on_click({
                                            let u = u.clone();
                                            let m = m.clone();
                                            move |_, window, cx| {
                                                u.update(cx, |i, cx| {
                                                    i.set_value(
                                                        "http://localhost:8080/v1",
                                                        window,
                                                        cx,
                                                    )
                                                });
                                                m.update(cx, |i, cx| {
                                                    i.set_value("whisper-1", window, cx)
                                                });
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("preset-speaches")
                                        .label("speaches (:8000)")
                                        .small()
                                        .ghost()
                                        .on_click({
                                            let u = u.clone();
                                            let m = m.clone();
                                            move |_, window, cx| {
                                                u.update(cx, |i, cx| {
                                                    i.set_value(
                                                        "http://localhost:8000/v1",
                                                        window,
                                                        cx,
                                                    )
                                                });
                                                m.update(cx, |i, cx| {
                                                    i.set_value(
                                                        "Systran/faster-whisper-large-v3",
                                                        window,
                                                        cx,
                                                    )
                                                });
                                            }
                                        }),
                                )
                                .child(
                                    Button::new("preset-mlx")
                                        .label("mlx-audio (:8000)")
                                        .small()
                                        .ghost()
                                        .on_click(move |_, window, cx| {
                                            u.update(cx, |i, cx| {
                                                i.set_value("http://localhost:8000/v1", window, cx)
                                            });
                                            m.update(cx, |i, cx| {
                                                i.set_value(
                                                    "mlx-community/whisper-large-v3-turbo",
                                                    window,
                                                    cx,
                                                )
                                            });
                                        }),
                                ),
                        )
                        .child(muted_label(base_url_label, theme))
                        .child(Input::new(&inputs.stt_url))
                        .child(muted_label(model_label, theme))
                        .child(Input::new(&inputs.stt_model))
                    })
                    .child(muted_label(input_lang_label, theme))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .child(
                                div().w(px(280.)).flex_shrink_0().child(
                                    Select::new(&inputs.stt_language)
                                        .small()
                                        .highlight_matches(true)
                                        .search_placeholder(input_lang_search),
                                ),
                            )
                            .children(quick_languages.into_iter().map(|(code, label)| {
                                let selected = selected_lang_code == code;
                                let ent = state_entity.clone();
                                let sel = inputs.stt_language.clone();
                                let btn_key = if code.is_empty() { "auto" } else { code };
                                Button::new(eid("stt-lang-quick", btn_key))
                                    .label(label)
                                    .small()
                                    .selected(selected)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        let next = if code.is_empty() {
                                            None
                                        } else {
                                            Some(code.to_string())
                                        };
                                        let code_str = code.to_string();
                                        sel.update(cx, |s, cx| {
                                            s.set_selected_value(&code_str, window, cx);
                                        });
                                        ent.update(cx, |st, cx| {
                                            st.config.stt_language = next;
                                            st.stt_test_status = None;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })),
                    )
                    .child(muted_label(input_lang_hint, theme))
                    .when(current != "apple-speech", |el| {
                        el.child(muted_label(api_key_label, theme))
                            .child(Input::new(&inputs.stt_key).mask_toggle())
                    })
                    .child(
                        h_flex()
                            .gap_2()
                            .child({
                                let ent = state_entity.clone();
                                let u = inputs.stt_url.clone();
                                let m = inputs.stt_model.clone();
                                let k = inputs.stt_key.clone();
                                let lang_sel = inputs.stt_language.clone();
                                Button::new("save-stt").label(save_stt).primary().on_click(
                                    move |_, window, cx| {
                                        let url_val = u.read(cx).value().to_string();
                                        let mdl_val = m.read(cx).value().to_string();
                                        let key_val = k.read(cx).value().to_string();
                                        let lang_val = lang_sel
                                            .read(cx)
                                            .selected_value()
                                            .and_then(|v| normalize_stt_language(Some(v)));
                                        ent.update(cx, |st, cx| {
                                            if st.config.stt_provider == "custom-whisper" {
                                                st.config.custom_whisper_base_url = url_val;
                                                st.config.custom_whisper_model = mdl_val;
                                            }
                                            st.config.stt_language = lang_val;
                                            let pid = st.config.stt_provider.clone();
                                            let _ = st.engine.creds.set_stt_key(&pid, &key_val);
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    },
                                )
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("test-stt")
                                    .label(test_connection)
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let res = ent
                                            .read(cx)
                                            .engine
                                            .test_stt()
                                            .map_err(|e| e.to_string());
                                        ent.update(cx, |st, cx| {
                                            st.stt_test_status = Some(res);
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when_some(test_status, |el, res| {
                        el.child(match res {
                            Ok(msg) => Tag::success().child(msg),
                            Err(err) => Tag::danger().child(err),
                        })
                    }),
            ),
        )
}

fn render_llm_tab(
    state_entity: &Entity<AppState>,
    inputs: &ModelsViewInputs,
    theme: &Theme,
    cx: &mut App,
) -> impl IntoElement {
    let s = state_entity.read(cx);
    let current = s.config.llm_provider.clone();
    let polish_enabled = s.config.polish_enabled;
    let needs_key = provider_requires_api_key(&current, &s.config.llm_base_url);
    let test_status = s.llm_test_status.clone();
    let ai_polishing = s.i18n.t("modelsPage.aiPolishing");
    let ai_polishing_desc = s.i18n.t("modelsPage.aiPolishingDesc");
    let select_llm = s.i18n.t("modelsPage.selectLlm");
    let local_suffix = s.i18n.t("modelsPage.localSuffix");
    let base_url_label = s.i18n.t("settings.baseUrl");
    let model_label = s.i18n.t("settings.model");
    let api_key_label = if needs_key {
        s.i18n.t("modelsPage.apiKeyKeychain")
    } else {
        s.i18n.t("modelsPage.apiKeyOptionalOllama")
    };
    let save_llm = s.i18n.t("modelsPage.saveLlm");
    let test_connection = s.i18n.t("onboarding.stt.testButton");

    v_flex()
        .gap_4()
        .w_full()
        .child(
            card_box(theme).child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(ai_polishing),
                            )
                            .child(muted_label(ai_polishing_desc, theme)),
                    )
                    .child({
                        let ent = state_entity.clone();
                        Switch::new("polish-enabled-switch")
                            .checked(polish_enabled)
                            .on_change(move |checked, window, cx| {
                                ent.update(cx, |st, cx| {
                                    st.config.polish_enabled = *checked;
                                    st.save_config(cx, Some(window));
                                    cx.notify();
                                });
                            })
                    }),
            ),
        )
        .child(
            card_box(theme).child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(select_llm),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(LLM_PRESETS.iter().map(|preset| {
                                let selected = current == preset.id;
                                let ent = state_entity.clone();
                                let llm_url = inputs.llm_url.clone();
                                let llm_model = inputs.llm_model.clone();
                                let llm_key = inputs.llm_key.clone();
                                let pid = preset.id;
                                let def_url = preset.default_base_url;
                                let def_model = preset.default_model;
                                let label = if preset.is_local {
                                    format!("{} {}", preset.label, local_suffix)
                                } else {
                                    preset.label.to_string()
                                };
                                Button::new(eid("llm-preset", pid))
                                    .label(label)
                                    .small()
                                    .selected(selected)
                                    .outline()
                                    .on_click(move |_, window, cx| {
                                        let key_val = ent
                                            .read(cx)
                                            .engine
                                            .creds
                                            .get_llm_key(pid)
                                            .unwrap_or_default();
                                        llm_url
                                            .update(cx, |i, cx| i.set_value(def_url, window, cx));
                                        llm_model
                                            .update(cx, |i, cx| i.set_value(def_model, window, cx));
                                        llm_key
                                            .update(cx, |i, cx| i.set_value(&key_val, window, cx));
                                        ent.update(cx, |st, cx| {
                                            st.config.llm_provider = pid.to_string();
                                            st.config.llm_base_url = def_url.to_string();
                                            st.config.llm_model = def_model.to_string();
                                            st.llm_test_status = None;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })),
                    ),
            ),
        )
        .child(
            card_box(theme).child(
                v_flex()
                    .gap_3()
                    .child(muted_label(base_url_label, theme))
                    .child(Input::new(&inputs.llm_url))
                    .child(muted_label(model_label, theme))
                    .child(Input::new(&inputs.llm_model))
                    .child(muted_label(api_key_label, theme))
                    .child(Input::new(&inputs.llm_key).mask_toggle())
                    .child(
                        h_flex()
                            .gap_2()
                            .child({
                                let ent = state_entity.clone();
                                let u = inputs.llm_url.clone();
                                let m = inputs.llm_model.clone();
                                let k = inputs.llm_key.clone();
                                Button::new("save-llm").label(save_llm).primary().on_click(
                                    move |_, window, cx| {
                                        let url_val = u.read(cx).value().to_string();
                                        let mdl_val = m.read(cx).value().to_string();
                                        let key_val = k.read(cx).value().to_string();
                                        ent.update(cx, |st, cx| {
                                            st.config.llm_base_url = url_val;
                                            st.config.llm_model = mdl_val;
                                            let pid = st.config.llm_provider.clone();
                                            let _ = st.engine.creds.set_llm_key(&pid, &key_val);
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    },
                                )
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("test-llm")
                                    .label(test_connection)
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let res = ent
                                            .read(cx)
                                            .engine
                                            .test_llm()
                                            .map_err(|e| e.to_string());
                                        ent.update(cx, |st, cx| {
                                            st.llm_test_status = Some(res);
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when_some(test_status, |el, res| {
                        el.child(match res {
                            Ok(msg) => Tag::success().child(msg),
                            Err(err) => Tag::danger().child(err),
                        })
                    }),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::{build_stt_language_items, selected_stt_language_code};
    use gpui_kit::component::select::SelectItem as _;

    #[test]
    fn stt_language_items_support_search_and_custom_codes() {
        assert_eq!(selected_stt_language_code(None), "");
        assert_eq!(selected_stt_language_code(Some("auto")), "");
        assert_eq!(selected_stt_language_code(Some("multi")), "");
        assert_eq!(selected_stt_language_code(Some("KO")), "ko");
        assert_eq!(selected_stt_language_code(Some("is")), "is");

        let items = build_stt_language_items("자동 감지", None);
        assert_eq!(items[0].code, "");
        assert!(items[0].matches("자동"));
        assert!(items[0].matches("auto"));

        let korean = items.iter().find(|i| i.code == "ko").unwrap();
        assert!(korean.matches("ko"));
        assert!(korean.matches("한국어"));
        assert!(korean.matches("Korean"));

        let custom_items = build_stt_language_items("Auto Detect", Some("is"));
        let custom = custom_items.iter().find(|i| i.code == "is").unwrap();
        assert!(custom.title.contains("is"));
    }
}

use crate::state::{ActiveTab, AppState};
use crate::views::dictionary::{render_dictionary, DictionaryInputs};
use crate::views::history::render_history;
use crate::views::home::render_home;
use crate::views::models::{render_models, ModelsViewInputs, SttLanguageItem};
use crate::views::personalization::{render_personalization, PersonalizationInputs};
use crate::views::settings::render_settings;
use crate::views::ui::{eid, muted_label};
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
    history_search: Entity<InputState>,
    personalization_inputs: PersonalizationInputs,
    dictionary_inputs: DictionaryInputs,
    last_ui_language: Language,
    active_drag_strip: Option<&'static str>,
}

impl MainWindowView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let last_ui_language = state.read(cx).i18n.language();
        let history_placeholder = state.read(cx).i18n.t("history.searchPlaceholder");
        let models_inputs = ModelsViewInputs::new(&state, window, cx);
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

        cx.observe_in(&state, window, |this, state, window, cx| {
            let (ui_lang, auto_label, stt_lang) = {
                let s = state.read(cx);
                (
                    s.i18n.language(),
                    s.i18n.t("settings.autoDetect"),
                    s.config.stt_language.clone(),
                )
            };
            let ui_lang_changed = this.last_ui_language != ui_lang;
            if ui_lang_changed {
                this.last_ui_language = ui_lang;
            }
            this.models_inputs.sync_stt_language(
                &auto_label,
                stt_lang.as_deref(),
                ui_lang_changed,
                window,
                cx,
            );
            cx.notify();
        })
        .detach();

        Self {
            state,
            models_inputs,
            history_search,
            personalization_inputs,
            dictionary_inputs,
            last_ui_language,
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
                                            render_settings(&self.state, cx).into_any_element()
                                        }
                                    }),
                            ),
                    ),
            )
    }
}

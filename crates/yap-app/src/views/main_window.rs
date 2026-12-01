use crate::state::{ActiveTab, AppState};
use crate::views::about::render_about;
use crate::views::dictionary::{render_dictionary, DictionaryInputs};
use crate::views::history::render_history;
use crate::views::home::render_home;
use crate::views::models::{render_models, ModelsViewInputs, SttLanguageItem};
use crate::views::personalization::{
    parse_polish_style, render_personalization, PersonalizationInputs,
};
use crate::views::settings::render_settings;
use crate::views::ui::{muted_label, ChoiceItem};
use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::{SearchableVec, SelectEvent};
use gpui_kit::component::setting::SettingsState;
use gpui_kit::component::sidebar::{Sidebar, SidebarCollapsible, SidebarGroup, SidebarMenuItem};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, IconName, InteractiveElementExt as _};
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
    settings_ui: Entity<SettingsState>,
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
        let personalization_inputs = PersonalizationInputs::new(&state, window, cx);
        let dictionary_inputs = DictionaryInputs::new(&state, window, cx);
        let history_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(history_placeholder));
        let settings_ui = cx.new(|cx| SettingsState::new(window, cx));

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
            settings_ui,
            history_search,
            personalization_inputs,
            dictionary_inputs,
            last_ui_language,
            last_installed_apps_gen,
            active_drag_strip: None,
        }
    }

    fn nav_item(
        &self,
        tab: ActiveTab,
        label: SharedString,
        icon: IconName,
        active: ActiveTab,
    ) -> SidebarMenuItem {
        let selected = active == tab;
        let ent = self.state.clone();
        SidebarMenuItem::new(label)
            .icon(icon)
            .active(selected)
            .on_click(move |_, _, cx| {
                ent.update(cx, |st, cx| {
                    st.active_tab = tab;
                    if matches!(
                        tab,
                        ActiveTab::History | ActiveTab::Dictionary | ActiveTab::Personalization
                    ) {
                        st.refresh_data();
                    }
                    cx.notify();
                });
            })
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

        let workspace = s.i18n.t("nav.group.workspace");
        let voice = s.i18n.t("nav.group.voice");
        let app_group = s.i18n.t("nav.group.app");
        let home = s.i18n.t("nav.home");
        let history = s.i18n.t("nav.history");
        let models = s.i18n.t("nav.models");
        let personalization = s.i18n.t("nav.personalization");
        let dictionary = s.i18n.t("nav.dictionary");
        let settings = s.i18n.t("nav.settings");
        let about = s.i18n.t("nav.about");

        h_flex()
            .size_full()
            .overflow_hidden()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                v_flex()
                    .h_full()
                    .flex_none()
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
                        Sidebar::new("main-sidebar")
                            .w(SIDEBAR_WIDTH)
                            .collapsible(SidebarCollapsible::None)
                            .flex_1()
                            .min_h_0()
                            .border_0()
                            .child(SidebarGroup::new(workspace).children([
                                self.nav_item(
                                    ActiveTab::Home,
                                    home.into(),
                                    IconName::LayoutDashboard,
                                    active_tab,
                                ),
                                self.nav_item(
                                    ActiveTab::History,
                                    history.into(),
                                    IconName::Inbox,
                                    active_tab,
                                ),
                            ]))
                            .child(SidebarGroup::new(voice).children([
                                self.nav_item(
                                    ActiveTab::Models,
                                    models.into(),
                                    IconName::Cpu,
                                    active_tab,
                                ),
                                self.nav_item(
                                    ActiveTab::Personalization,
                                    personalization.into(),
                                    IconName::CircleUser,
                                    active_tab,
                                ),
                                self.nav_item(
                                    ActiveTab::Dictionary,
                                    dictionary.into(),
                                    IconName::BookOpen,
                                    active_tab,
                                ),
                            ]))
                            .child(SidebarGroup::new(app_group).children([
                                self.nav_item(
                                    ActiveTab::Settings,
                                    settings.into(),
                                    IconName::Settings,
                                    active_tab,
                                ),
                                self.nav_item(
                                    ActiveTab::About,
                                    about.into(),
                                    IconName::Info,
                                    active_tab,
                                ),
                            ]))
                            .footer(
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
                            .child(match active_tab {
                                ActiveTab::Settings => {
                                    render_settings(&self.state, &self.settings_ui, cx)
                                        .into_any_element()
                                }
                                other => v_flex()
                                    .id("main-scroll-area")
                                    .size_full()
                                    .min_w_0()
                                    .overflow_y_scrollbar()
                                    .px_6()
                                    .pb_6()
                                    .when(is_fullscreen, |el| el.pt_6())
                                    .when(!is_fullscreen, |el| el.pt_2())
                                    .child(match other {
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
                                        ActiveTab::About => {
                                            render_about(&self.state, cx).into_any_element()
                                        }
                                        ActiveTab::Settings => div().into_any_element(),
                                    })
                                    .into_any_element(),
                            }),
                    ),
            )
    }
}

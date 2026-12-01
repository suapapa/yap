use crate::state::AppState;
use crate::views::ui::{card_box, eid, muted_label};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::events::VoiceMode;
use yap_core::output::copy_to_clipboard;

pub fn render_history(
    state_entity: &Entity<AppState>,
    search_input: &Entity<InputState>,
    cx: &mut App,
) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let entries = s.history.clone();
    let filter_ix = match s.history_mode_filter {
        None => 0,
        Some(VoiceMode::Dictation) => 1,
        Some(VoiceMode::Ask) => 2,
        Some(VoiceMode::Translate) => 3,
    };
    let title = s.i18n.t("history.title");
    let clear_all = s.i18n.t("history.clearAll");
    let search_label = s.i18n.t("dictionary.search");
    let tab_all = s.i18n.t("history.tabs.all");
    let tab_dictate = s.i18n.t("history.tabs.dictate");
    let tab_ask = s.i18n.t("history.tabs.ask");
    let tab_translate = s.i18n.t("history.translateTab");
    let empty_label = if s.history_query.trim().is_empty() && s.history_mode_filter.is_none() {
        s.i18n.t("history.noHistory")
    } else {
        s.i18n.t("history.noResults")
    };
    let copy_label = s.i18n.t("ask.copy");
    let retry_label = s.i18n.t("history.item.retry");
    let delete_label = s.i18n.t("dictionary.delete");
    let raw_prefix = s.i18n.t("history.rawPrefix");

    v_flex()
        .gap_4()
        .w_full()
        .min_w_0()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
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
                    Button::new("history-clear")
                        .icon(IconName::Delete)
                        .label(clear_all)
                        .small()
                        .danger()
                        .outline()
                        .flex_shrink_0()
                        .on_click(move |_, _, cx| {
                            ent.update(cx, |st, cx| {
                                let _ = st.engine.db.clear_history();
                                st.refresh_data();
                                cx.notify();
                            });
                        })
                }),
        )
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w_0().child(Input::new(search_input)))
                .child({
                    let ent = state_entity.clone();
                    let s_inp = search_input.clone();
                    Button::new("history-search-btn")
                        .label(search_label)
                        .small()
                        .outline()
                        .flex_shrink_0()
                        .on_click(move |_, _, cx| {
                            let q = s_inp.read(cx).value().to_string();
                            ent.update(cx, |st, cx| {
                                st.history_query = q;
                                st.refresh_data();
                                cx.notify();
                            });
                        })
                })
                .child({
                    let ent = state_entity.clone();
                    TabBar::new("history-mode-filter")
                        .segmented()
                        .flex_shrink_0()
                        .selected_index(filter_ix)
                        .on_click(move |ix, _, cx| {
                            ent.update(cx, |st, cx| {
                                st.history_mode_filter = match *ix {
                                    1 => Some(VoiceMode::Dictation),
                                    2 => Some(VoiceMode::Ask),
                                    3 => Some(VoiceMode::Translate),
                                    _ => None,
                                };
                                st.refresh_data();
                                cx.notify();
                            });
                        })
                        .child(Tab::new().label(tab_all))
                        .child(Tab::new().label(tab_dictate))
                        .child(Tab::new().label(tab_ask))
                        .child(Tab::new().label(tab_translate))
                }),
        )
        .when(entries.is_empty(), |el| {
            el.child(
                card_box(&theme)
                    .w_full()
                    .child(muted_label(empty_label, &theme)),
            )
        })
        .children(entries.into_iter().map(|entry| {
            let main_text = entry
                .answer_text
                .clone()
                .unwrap_or_else(|| entry.polished_text.clone());
            let copy_val = main_text.clone();
            let id = entry.id;
            let show_raw = entry.raw_text != main_text && !entry.raw_text.is_empty();
            let copy_label = copy_label.clone();
            let retry_label = retry_label.clone();
            let delete_label = delete_label.clone();
            let raw_text = if show_raw {
                Some(raw_prefix.replace("{{text}}", &entry.raw_text))
            } else {
                None
            };

            card_box(&theme).w_full().min_w_0().child(
                v_flex()
                    .gap_2()
                    .w_full()
                    .min_w_0()
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap_2()
                            .justify_between()
                            .items_center()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .flex_wrap()
                                    .gap_2()
                                    .items_center()
                                    .child(Tag::primary().child(format!("{:?}", entry.mode)))
                                    .child(Tag::secondary().child(entry.context_label.clone()))
                                    .child(muted_label(
                                        entry.created_at.chars().take(19).collect::<String>(),
                                        &theme,
                                    )),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .gap_1()
                                    .child(
                                        Button::new(eid("hist-copy", id))
                                            .icon(IconName::Copy)
                                            .tooltip(copy_label.clone())
                                            .accessibility_label(copy_label)
                                            .small()
                                            .ghost()
                                            .on_click(move |_, _, _| {
                                                let _ = copy_to_clipboard(&copy_val);
                                            }),
                                    )
                                    .when(entry.has_audio, |el| {
                                        let ent = state_entity.clone();
                                        el.child(
                                            Button::new(eid("hist-retry", id))
                                                .icon(IconName::RefreshCw)
                                                .tooltip(retry_label.clone())
                                                .accessibility_label(retry_label)
                                                .small()
                                                .ghost()
                                                .on_click(move |_, _, cx| {
                                                    let eng = ent.read(cx).engine.clone();
                                                    let _ = eng.retry_history_entry(id);
                                                    ent.update(cx, |st, cx| {
                                                        st.refresh_data();
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    })
                                    .child({
                                        let ent = state_entity.clone();
                                        Button::new(eid("hist-del", id))
                                            .icon(IconName::Delete)
                                            .tooltip(delete_label.clone())
                                            .accessibility_label(delete_label)
                                            .small()
                                            .danger()
                                            .on_click(move |_, _, cx| {
                                                ent.update(cx, |st, cx| {
                                                    let _ = st.engine.db.delete_history(id);
                                                    st.refresh_data();
                                                    cx.notify();
                                                });
                                            })
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_sm()
                            .text_color(theme.foreground)
                            .child(main_text),
                    )
                    .when_some(raw_text, |el, text| {
                        el.child(muted_label(text, &theme).w_full().min_w_0())
                    }),
            )
        }))
}

use crate::state::AppState;
use crate::views::ui::{card_box, eid, muted_label, shortcut_badge};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    h_flex, v_flex, ActiveTheme as _, Disableable as _, Sizable as _, Theme,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::Arc;
use yap_core::events::{PipelineState, VoiceMode};
use yap_core::output::copy_to_clipboard;
use yap_core::stt::config::normalize_stt_language;
use yap_scenes::heatmap::build_heatmap;

pub fn render_home(state_entity: &Entity<AppState>, cx: &mut App) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let is_recording = s.pipeline_state == PipelineState::Recording;
    let is_busy = s.pipeline_state != PipelineState::Idle;

    let dict_combo = s.config.hotkeys.dictation.format_combo();
    let ask_combo = s.config.hotkeys.ask.format_combo();
    let trans_combo = s.config.hotkeys.translate.format_combo();

    let total_words = s.stats.total_words;
    let total_sessions = s.stats.total_sessions;
    let streak_days = s.stats.streak_days;
    let avg_secs = s
        .stats
        .total_duration_ms
        .checked_div(total_sessions)
        .unwrap_or(0)
        / 1000;

    let today = chrono::Local::now().date_naive();
    let heatmap = build_heatmap(&s.stats.daily_activity, today, 20);
    let recent: Vec<_> = s.history.iter().take(5).cloned().collect();
    let title = s.i18n.t("nav.home");
    let shortcuts_title = s.i18n.t("settings.hotkey");
    let shortcuts_hint = s.i18n.t("shortcuts.homeGuideHint");
    let dictate_label = s.i18n.t("shortcuts.dictateTitle");
    let ask_label = s.i18n.t("shortcuts.askTitle");
    let translate_label = s.i18n.t("shortcuts.translateTitle");
    let ask_btn = s.i18n.t("nav.ask");
    let stop_label = s.i18n.t("home.stopRecording");
    let start_dictate = s.i18n.t("home.startDictation");
    let words_label = s.i18n.t("home.stats.words");
    let recordings_label = s.i18n.t("home.recordings");
    let streak_label = s.i18n.t("home.activity.currentStreak");
    let avg_duration_label = s.i18n.t("home.avgDuration");
    let activity_title = s.i18n.t("home.activityWeeks");
    let recent_title = s.i18n.t("home.recentTranscripts");
    let empty_recent = s.i18n.t("home.emptyRecent");
    let copy_label = s.i18n.t("ask.copy");
    let stt_provider_label = s.i18n.t("home.sttProvider");
    let llm_provider_label = s.i18n.t("home.llmProvider");
    let stt_name = match normalize_stt_language(s.config.stt_language.as_deref()) {
        Some(lang) => format!("{} ({lang})", s.config.stt_provider),
        None => s.config.stt_provider.clone(),
    };
    let llm_name = s.config.llm_model.clone();
    let config_summary =
        format!("{stt_provider_label}: {stt_name}  ·  {llm_provider_label}: {llm_name}");

    v_flex()
        .gap_5()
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
                    v_flex()
                        .gap_1()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.foreground)
                                .child(title),
                        )
                        .child(muted_label(config_summary, &theme).w_full().min_w_0()),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .gap_2()
                        .child({
                            let ent = state_entity.clone();
                            let label = if is_recording {
                                stop_label
                            } else {
                                start_dictate
                            };
                            let btn = Button::new("home-dictate").label(label);
                            let btn = if is_recording {
                                btn.danger()
                            } else {
                                btn.primary()
                            };
                            btn.disabled(is_busy && !is_recording)
                                .on_click(move |_, _, cx| {
                                    let engine = Arc::clone(&ent.read(cx).engine);
                                    engine.toggle_recording(VoiceMode::Dictation);
                                })
                        })
                        .child({
                            let ent = state_entity.clone();
                            Button::new("home-ask")
                                .label(ask_btn)
                                .outline()
                                .disabled(is_busy)
                                .on_click(move |_, _, cx| {
                                    let engine = Arc::clone(&ent.read(cx).engine);
                                    engine.toggle_recording(VoiceMode::Ask);
                                })
                        })
                        .child({
                            let ent = state_entity.clone();
                            Button::new("home-translate")
                                .label(translate_label.clone())
                                .outline()
                                .disabled(is_busy)
                                .on_click(move |_, _, cx| {
                                    let engine = Arc::clone(&ent.read(cx).engine);
                                    engine.toggle_recording(VoiceMode::Translate);
                                })
                        }),
                ),
        )
        .child(
            card_box(&theme).w_full().child(
                v_flex()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(shortcuts_title),
                    )
                    .child(muted_label(shortcuts_hint, &theme))
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_4()
                            .child(shortcut_badge(dictate_label, &dict_combo, &theme))
                            .child(shortcut_badge(ask_label, &ask_combo, &theme))
                            .child(shortcut_badge(translate_label, &trans_combo, &theme)),
                    ),
            ),
        )
        .child(
            h_flex()
                .gap_3()
                .w_full()
                .child(stat_card(&words_label, &total_words.to_string(), &theme))
                .child(stat_card(
                    &recordings_label,
                    &total_sessions.to_string(),
                    &theme,
                ))
                .child(stat_card(&streak_label, &format!("{streak_days}d"), &theme))
                .child(stat_card(
                    &avg_duration_label,
                    &format!("{avg_secs}s"),
                    &theme,
                )),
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
                            .child(activity_title),
                    )
                    .child(h_flex().gap_1().children(heatmap.into_iter().map(|col| {
                        v_flex().gap_1().children(col.into_iter().map(|cell| {
                            let color = if cell.in_future {
                                theme.transparent
                            } else {
                                match cell.level {
                                    0 => theme.muted,
                                    1 => theme.primary.opacity(0.28),
                                    2 => theme.primary.opacity(0.52),
                                    3 => theme.primary.opacity(0.76),
                                    _ => theme.primary,
                                }
                            };
                            div().w(px(13.)).h(px(13.)).rounded(px(3.)).bg(color)
                        }))
                    }))),
            ),
        )
        .child(
            card_box(&theme).w_full().min_w_0().child(
                v_flex()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(recent_title),
                    )
                    .when(recent.is_empty(), |el| {
                        el.child(muted_label(empty_recent.clone(), &theme))
                    })
                    .children(recent.into_iter().map(|item| {
                        let display_text = item
                            .answer_text
                            .clone()
                            .unwrap_or_else(|| item.polished_text.clone());
                        let copy_text = display_text.clone();
                        let copy_btn = copy_label.clone();
                        let id = item.id;
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .justify_between()
                            .items_center()
                            .gap_3()
                            .p_2()
                            .rounded_md()
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .child(
                                v_flex()
                                    .gap_1()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .flex_wrap()
                                            .child(
                                                Tag::secondary().child(format!("{:?}", item.mode)),
                                            )
                                            .child(muted_label(item.context_label, &theme)),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(theme.foreground)
                                            .child(truncate_chars(&display_text, 120)),
                                    ),
                            )
                            .child(
                                Button::new(eid("recent-copy", id))
                                    .label(copy_btn)
                                    .small()
                                    .ghost()
                                    .flex_shrink_0()
                                    .on_click(move |_, _, _| {
                                        let _ = copy_to_clipboard(&copy_text);
                                    }),
                            )
                    })),
            ),
        )
}

fn stat_card(title: &str, value: &str, theme: &Theme) -> impl IntoElement {
    card_box(theme).flex_1().child(
        v_flex()
            .gap_1()
            .child(muted_label(title.to_string(), theme))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.foreground)
                    .child(value.to_string()),
            ),
    )
}

fn truncate_chars(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push_str("...");
    }
    out
}

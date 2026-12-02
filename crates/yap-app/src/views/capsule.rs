use crate::state::AppState;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::sync::Arc;
use yap_core::events::{PipelineState, VoiceMode};

pub struct CapsuleView {
    pub state: Entity<AppState>,
}

impl CapsuleView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }
}

impl Render for CapsuleView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let s = self.state.read(cx);
        let pstate = s.pipeline_state;
        let mode = s.voice_mode;
        let bars = s.waveform_bars;
        let target_lang = s.config.target_lang.clone();
        let alert = s.alert.clone();
        let ask_label = s.i18n.t("ask.title");

        let elapsed_secs = s.recording_started_at.map_or(0, |t| t.elapsed().as_secs());
        let timer_text = format!("{:02}:{:02}", elapsed_secs / 60, elapsed_secs % 60);

        let status_label = if let Some(ref a) = alert {
            a.message.clone()
        } else {
            match pstate {
                PipelineState::Idle => s.i18n.t("capsule.ready"),
                PipelineState::Preparing => s.i18n.t("capsule.preparing"),
                PipelineState::Recording => s.i18n.t("capsule.listening"),
                PipelineState::Transcribing => s.i18n.t("capsule.transcribing"),
                PipelineState::Polishing => s.i18n.t("capsule.polishing"),
                PipelineState::Outputting => s.i18n.t("capsule.inserting"),
            }
        };

        let ent_cancel = self.state.clone();
        let listening = pstate == PipelineState::Recording;
        // Tray-style mark (no plate). Red while listening, black otherwise.
        let (icon_path, icon_id) = if listening {
            (
                "images/app-icon-mark-listening.svg",
                "capsule-app-icon-listening",
            )
        } else {
            ("images/app-icon-mark.svg", "capsule-app-icon")
        };

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.transparent)
            .child(
                h_flex()
                    .w(px(330.))
                    .h(px(48.))
                    .px_3()
                    .gap_3()
                    .items_center()
                    .justify_between()
                    .rounded_full()
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                // Slightly larger than the old 18px plated icon so the
                                // transparent-background mark keeps similar visual weight.
                                img(icon_path)
                                    .id(icon_id)
                                    .object_fit(ObjectFit::Contain)
                                    .w(px(22.))
                                    .h(px(22.)),
                            )
                            .when(mode == VoiceMode::Translate, |el| {
                                el.child(Tag::primary().child(target_lang))
                            })
                            .when(mode == VoiceMode::Ask, |el| {
                                el.child(Tag::secondary().child(ask_label))
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.foreground)
                                    .child(status_label),
                            ),
                    )
                    .child(h_flex().gap_0p5().items_center().h(px(22.)).children(
                        bars.into_iter().map(|lvl| {
                            let h = 4.0 + (lvl * 16.0);
                            div().w(px(2.5)).h(px(h)).rounded_full().bg(theme.primary)
                        }),
                    ))
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(timer_text),
                            )
                            .child(
                                Button::new("capsule-cancel")
                                    .label("×")
                                    .small()
                                    .ghost()
                                    .on_click(move |_, _, cx| {
                                        let eng = Arc::clone(&ent_cancel.read(cx).engine);
                                        eng.cancel_recording();
                                    }),
                            ),
                    ),
            )
    }
}

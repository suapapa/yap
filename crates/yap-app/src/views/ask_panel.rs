use crate::state::AppState;
use crate::views::ui::muted_label;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::output::copy_to_clipboard;

pub struct AskPanelView {
    pub state: Entity<AppState>,
}

impl AskPanelView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }
}

impl Render for AskPanelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let s = self.state.read(cx);
        let ask = s.ask_session.clone();
        let ans_copy = ask.answer.clone();
        let ent_copy = self.state.clone();

        let ask_anything = s.i18n.t("settings.askAnything");
        let thinking = s.i18n.t("ask.thinking");
        let listening = s.i18n.t("ask.listening");
        let copy_label = s.i18n.t("ask.copy");
        let copied_label = s.i18n.t("ask.copied");
        let waiting = s.i18n.t("ask.waitingResponse");

        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .rounded_xl()
            .bg(theme.group_box)
            .border_1()
            .border_color(theme.border)
            .shadow_xl()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Tag::primary().child(ask_anything))
                            .when(ask.streaming, |el| el.child(muted_label(thinking, &theme))),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("ask-copy")
                                    .label(if ask.copied { copied_label } else { copy_label })
                                    .small()
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let _ = copy_to_clipboard(&ans_copy);
                                        ent_copy.update(cx, |st, cx| {
                                            st.ask_session.copied = true;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("ask-close")
                                    .label("×")
                                    .small()
                                    .ghost()
                                    .on_click(|_, window, _| {
                                        window.remove_window();
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.border)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.foreground)
                    .child(if ask.question.is_empty() {
                        listening
                    } else {
                        ask.question
                    }),
            )
            .child(
                div()
                    .id("ask-answer-scroll")
                    .flex_1()
                    .overflow_y_scrollbar()
                    .child(if ask.answer.is_empty() {
                        muted_label(waiting, &theme).into_any_element()
                    } else {
                        TextView::markdown("ask-md-view", ask.answer)
                            .selectable(true)
                            .into_any_element()
                    }),
            )
    }
}

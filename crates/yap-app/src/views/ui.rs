use gpui_kit::component::{h_flex, Theme};
use gpui_kit::*;
use yap_scenes::hotkey_labels::hotkey_parts;

pub fn muted_label(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(text.into())
}

pub fn card_box(theme: &Theme) -> Div {
    div()
        .min_w_0()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.group_box)
}

pub fn eid(prefix: &str, key: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{prefix}-{key}")))
}

pub fn keycap_row(combo: &str, theme: &Theme) -> Div {
    let parts = hotkey_parts(combo);
    if parts.is_empty() {
        return h_flex().child(muted_label("—", theme));
    }
    h_flex()
        .gap_1()
        .items_center()
        .children(parts.into_iter().map(|part| {
            div()
                .px_2()
                .py_0p5()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(part)
        }))
}

pub fn shortcut_badge(
    label: impl Into<SharedString>,
    combo: &str,
    theme: &Theme,
) -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(muted_label(label, theme))
        .child(keycap_row(combo, theme))
}

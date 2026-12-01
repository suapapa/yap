use crate::state::AppState;
use crate::views::ui::{muted_label, page_header, section};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::*;

const APP_NAME: &str = "YAP";

pub fn render_about(state_entity: &Entity<AppState>, cx: &mut App) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let description = s.i18n.t("settings.aboutPage.description");
    let version_label = s.i18n.t("settings.aboutPage.version");
    let version = env!("YAP_GIT_VERSION");

    v_flex()
        .gap_5()
        .w_full()
        .min_w_0()
        .child(page_header(
            APP_NAME,
            Some(description.clone().into()),
            &theme,
        ))
        .child(
            section(APP_NAME).child(
                v_flex()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .child(
                                img("images/app-icon.svg")
                                    .id("about-app-icon")
                                    .w(px(56.))
                                    .h(px(56.))
                                    .rounded(px(12.)),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(APP_NAME),
                            ),
                    )
                    .child(muted_label(description, &theme))
                    .child(muted_label(format!("{version_label} {version}"), &theme)),
            ),
        )
}

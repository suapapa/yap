use crate::state::AppState;
use crate::views::ui::muted_label;
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants as _};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _};
use gpui_kit::*;

pub fn render_about(state_entity: &Entity<AppState>, cx: &mut App) -> impl IntoElement {
    let s = state_entity.read(cx);
    let theme = cx.theme().clone();
    let description = s.i18n.t("settings.aboutPage.description");
    let full_name = s.i18n.t("settings.aboutPage.fullName");
    let version_label = s.i18n.t("settings.aboutPage.version");
    let copyright = s.i18n.t("settings.aboutPage.copyright");
    let version = env!("YAP_GIT_VERSION");

    GroupBox::new().outline().w_full().min_w_0().child(
        v_flex()
            .gap_3()
            .w_full()
            .min_w_0()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        // SVG already includes rounded corners; avoid an extra
                        // `.rounded()` clip mask that introduces stair-step aliasing.
                        img("images/app-icon.svg")
                            .id("about-app-icon")
                            .object_fit(ObjectFit::Contain)
                            .w(px(56.))
                            .h(px(56.)),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.foreground)
                            .child(full_name),
                    ),
            )
            .child(muted_label(description, &theme))
            .child(muted_label(format!("{version_label} {version}"), &theme))
            .child(muted_label(copyright, &theme)),
    )
}

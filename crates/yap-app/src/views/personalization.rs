use crate::state::AppState;
use crate::views::ui::{
    choice_item, choice_select, choice_select_row, eid, muted_label, new_choice_select,
    page_header, section, sync_choice_select, ChoiceItem,
};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::select::{SearchableVec, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{BTreeMap, HashSet};
use yap_core::app_detector::{AppMapping, ContextFamily, InstalledApp};
use yap_core::config::PolishStyle;
use yap_core::output::copy_to_clipboard;
use yap_core::personalization::{prompt_for_scene_id, style_instruction};
use yap_scenes::scenes::{
    import_custom_scenes_json, serialize_custom_scenes, CustomScene, BUILTIN_SCENES,
};

pub fn polish_style_id(style: PolishStyle) -> &'static str {
    style.as_str()
}

pub fn parse_polish_style(id: &str) -> Option<PolishStyle> {
    match id {
        "off" => Some(PolishStyle::Off),
        "minimal" => Some(PolishStyle::Minimal),
        "clean" => Some(PolishStyle::Clean),
        "structured" => Some(PolishStyle::Structured),
        "professional" => Some(PolishStyle::Professional),
        "custom" => Some(PolishStyle::Custom),
        _ => None,
    }
}

pub fn build_polish_style_items(state_entity: &Entity<AppState>, cx: &App) -> Vec<ChoiceItem> {
    let s = state_entity.read(cx);
    [
        (PolishStyle::Off, s.i18n.t("home.shortcutOff")),
        (
            PolishStyle::Minimal,
            s.i18n.t("settings.polishStyleMinimal"),
        ),
        (PolishStyle::Clean, s.i18n.t("settings.polishStyleClean")),
        (
            PolishStyle::Structured,
            s.i18n.t("settings.polishStyleStructured"),
        ),
        (
            PolishStyle::Professional,
            s.i18n.t("settings.polishStyleProfessional"),
        ),
        (PolishStyle::Custom, s.i18n.t("personalization.styleCustom")),
    ]
    .into_iter()
    .map(|(style, label)| choice_item(style.as_str(), label))
    .collect()
}

pub fn build_scene_items(state_entity: &Entity<AppState>, cx: &App) -> Vec<ChoiceItem> {
    let s = state_entity.read(cx);
    let custom = s.config.personalization.custom_scenes.clone();
    let mut items: Vec<ChoiceItem> = BUILTIN_SCENES
        .iter()
        .map(|sc| choice_item(sc.id, s.i18n.t(sc.name_key)))
        .collect();
    items.extend(custom.into_iter().map(|sc| choice_item(sc.id, sc.name)));
    items
}

fn active_scene_display_name(
    active_scene_id: &str,
    custom_scenes: &[CustomScene],
    i18n: &yap_scenes::i18n::I18n,
) -> String {
    if let Some(custom) = custom_scenes.iter().find(|cs| cs.id == active_scene_id) {
        return if custom.name.trim().is_empty() {
            custom.id.clone()
        } else {
            custom.name.clone()
        };
    }
    if let Some(builtin) = BUILTIN_SCENES.iter().find(|sc| sc.id == active_scene_id) {
        return i18n.t(builtin.name_key);
    }
    active_scene_id.to_string()
}

fn family_label(family: ContextFamily, i18n: &yap_scenes::i18n::I18n) -> String {
    let key = format!("personalization.family.{}", family.as_str());
    let translated = i18n.t(&key);
    if translated == key {
        family.display_name().to_string()
    } else {
        translated
    }
}

pub fn build_family_items(state_entity: &Entity<AppState>, cx: &App) -> Vec<ChoiceItem> {
    let i18n = &state_entity.read(cx).i18n;
    ContextFamily::ALL
        .iter()
        .copied()
        .map(|family| choice_item(family.as_str(), family_label(family, i18n)))
        .collect()
}

pub fn build_installed_app_items(apps: &[InstalledApp], empty_label: &str) -> Vec<ChoiceItem> {
    let mut items = vec![choice_item("", empty_label)];
    items.extend(apps.iter().map(|app| {
        let title = if app.display_name.is_empty() {
            app.bundle_id.clone()
        } else {
            format!("{} ({})", app.display_name, app.bundle_id)
        };
        choice_item(app.bundle_id.clone(), title)
    }));
    items
}

pub struct PersonalizationInputs {
    pub personal_prompt: Entity<InputState>,
    pub polish_style: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub active_scene: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub new_scene_name: Entity<InputState>,
    pub new_scene_prompt: Entity<InputState>,
    pub mapping_app: Entity<SelectState<SearchableVec<ChoiceItem>>>,
    pub mapping_family: Entity<SelectState<SearchableVec<ChoiceItem>>>,
}

impl PersonalizationInputs {
    pub fn new(state_entity: &Entity<AppState>, window: &mut Window, cx: &mut App) -> Self {
        let (
            default_personal,
            placeholder_prompt,
            scene_name,
            scene_prompt,
            polish_style,
            active_scene_id,
            select_app_label,
            installed_apps,
        ) = {
            let s = state_entity.read(cx);
            (
                s.config.personalization.personal_style_prompt.clone(),
                s.i18n.t("personalization.placeholderPrompt"),
                s.i18n.t("scenes.sceneName"),
                s.i18n.t("personalization.placeholderScenePrompt"),
                s.config.personalization.polish_style,
                s.config.personalization.active_scene_id.clone(),
                s.i18n.t("personalization.selectApp"),
                s.installed_apps.clone(),
            )
        };
        let personal_prompt = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder_prompt)
                .default_value(&default_personal)
        });
        let polish_style = new_choice_select(
            build_polish_style_items(state_entity, cx),
            polish_style_id(polish_style),
            false,
            window,
            cx,
        );
        let active_scene = new_choice_select(
            build_scene_items(state_entity, cx),
            &active_scene_id,
            true,
            window,
            cx,
        );
        let new_scene_name = cx.new(|cx| InputState::new(window, cx).placeholder(scene_name));
        let new_scene_prompt = cx.new(|cx| InputState::new(window, cx).placeholder(scene_prompt));
        let mapping_app = new_choice_select(
            build_installed_app_items(&installed_apps, &select_app_label),
            "",
            true,
            window,
            cx,
        );
        let mapping_family = new_choice_select(
            build_family_items(state_entity, cx),
            ContextFamily::WorkChat.as_str(),
            false,
            window,
            cx,
        );
        Self {
            personal_prompt,
            polish_style,
            active_scene,
            new_scene_name,
            new_scene_prompt,
            mapping_app,
            mapping_family,
        }
    }

    pub fn sync_from_config(
        &self,
        state_entity: &Entity<AppState>,
        force_labels: bool,
        refresh_apps: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (style, scene_id, select_app_label, installed_apps) = {
            let s = state_entity.read(cx);
            (
                s.config.personalization.polish_style,
                s.config.personalization.active_scene_id.clone(),
                s.i18n.t("personalization.selectApp"),
                s.installed_apps.clone(),
            )
        };
        sync_choice_select(
            &self.polish_style,
            force_labels.then(|| build_polish_style_items(state_entity, cx)),
            polish_style_id(style),
            window,
            cx,
        );
        // Scene list can change via import/add/delete, so always rebuild items.
        sync_choice_select(
            &self.active_scene,
            Some(build_scene_items(state_entity, cx)),
            &scene_id,
            window,
            cx,
        );
        let selected_family = self
            .mapping_family
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or_else(|| ContextFamily::WorkChat.as_str().to_string());
        let selected_app = self
            .mapping_app
            .read(cx)
            .selected_value()
            .cloned()
            .unwrap_or_default();
        if force_labels {
            sync_choice_select(
                &self.mapping_family,
                Some(build_family_items(state_entity, cx)),
                &selected_family,
                window,
                cx,
            );
        }
        if force_labels || refresh_apps {
            sync_choice_select(
                &self.mapping_app,
                Some(build_installed_app_items(
                    &installed_apps,
                    &select_app_label,
                )),
                &selected_app,
                window,
                cx,
            );
        }
    }
}

pub fn render_personalization(
    state_entity: &Entity<AppState>,
    inputs: &PersonalizationInputs,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (
        active_scene_id,
        active_scene_prompt,
        scene_prompt_peek_open,
        polish_style_prompt,
        polish_style_prompt_peek_open,
        custom_scenes,
        context_enabled,
        mappings,
        preview_view,
        page_title,
        polish_style_label,
        personal_instructions,
        save_instructions,
        test_preview,
        active_scene_label,
        select_scene_label,
        peek_prompt_label,
        hide_prompt_label,
        prompt_template_label,
        copy_prompt_label,
        import_label,
        export_label,
        my_scenes,
        add_scene,
        delete_label,
        context_label,
        context_hint,
        mapping_family_label,
        add_mapping_label,
        refresh_apps_label,
        mapping_multi_hint,
        no_mappings_label,
        remove_label,
        family_labels,
        installed_apps,
    ) = {
        let s = state_entity.read(cx);
        let active_scene_id = s.config.personalization.active_scene_id.clone();
        let scene_prompt_peek_open = s.scene_prompt_peek_open;
        let active_scene_prompt = scene_prompt_peek_open
            .then(|| prompt_for_scene_id(&s.config.personalization, &active_scene_id));
        let polish_style_prompt_peek_open = s.polish_style_prompt_peek_open;
        let polish_style_prompt = polish_style_prompt_peek_open.then(|| {
            style_instruction(
                s.config.personalization.polish_style,
                &s.config.personalization.custom_prompt,
            )
        });
        let custom_scenes = s.config.personalization.custom_scenes.clone();
        let active_name = active_scene_display_name(&active_scene_id, &custom_scenes, &s.i18n);
        let preview_view = s.scene_preview_output.as_ref().map(|res| match res {
            Ok(txt) => Ok(s
                .i18n
                .t_args("personalization.previewPrefix", &[("text", txt)])),
            Err(err) => Err(err.clone()),
        });
        let family_labels: BTreeMap<ContextFamily, String> = ContextFamily::ALL
            .iter()
            .copied()
            .map(|family| (family, family_label(family, &s.i18n)))
            .collect();
        (
            active_scene_id,
            active_scene_prompt,
            scene_prompt_peek_open,
            polish_style_prompt,
            polish_style_prompt_peek_open,
            custom_scenes,
            s.config.personalization.context_adaptation_enabled,
            s.app_mappings.clone(),
            preview_view,
            s.i18n.t("personalization.pageTitle"),
            s.i18n.t("settings.polishStyle"),
            s.i18n.t("personalization.personalInstructions"),
            s.i18n.t("personalization.saveInstructions"),
            s.i18n.t("personalization.testPreview"),
            s.i18n
                .t_args("scenes.activeScene", &[("name", &active_name)]),
            s.i18n.t("scenes.selectScene"),
            s.i18n.t("scenes.peekPrompt"),
            s.i18n.t("scenes.hidePrompt"),
            s.i18n.t("scenes.promptTemplate"),
            s.i18n.t("scenes.copyPrompt"),
            s.i18n.t("scenes.import"),
            s.i18n.t("scenes.export"),
            s.i18n.t("scenes.myScenes"),
            s.i18n.t("personalization.addScene"),
            s.i18n.t("dictionary.delete"),
            s.i18n.t("settings.contextAdaptation"),
            s.i18n.t("settings.contextAdaptationHint"),
            s.i18n.t("settings.mappingFamily"),
            s.i18n.t("personalization.addMapping"),
            s.i18n.t("personalization.refreshApps"),
            s.i18n.t("personalization.mappingMultiHint"),
            s.i18n.t("settings.mappingNoMappings"),
            s.i18n.t("translationTargets.remove"),
            family_labels,
            s.installed_apps.clone(),
        )
    };

    let mut grouped: BTreeMap<ContextFamily, Vec<AppMapping>> = BTreeMap::new();
    for mapping in mappings {
        grouped.entry(mapping.family).or_default().push(mapping);
    }

    v_flex()
        .gap_5()
        .w_full()
        .child(page_header(page_title, None, &theme))
        .child(
            section(polish_style_label.clone()).child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(choice_select_row(
                                        polish_style_label,
                                        &inputs.polish_style,
                                    )),
                            )
                            .child({
                                let ent = state_entity.clone();
                                let peek_open = polish_style_prompt_peek_open;
                                let tooltip = if peek_open {
                                    hide_prompt_label.clone()
                                } else {
                                    peek_prompt_label.clone()
                                };
                                Button::new("peek-polish-style-prompt")
                                    .icon(if peek_open {
                                        IconName::EyeOff
                                    } else {
                                        IconName::Eye
                                    })
                                    .tooltip(tooltip.clone())
                                    .accessibility_label(tooltip)
                                    .small()
                                    .outline()
                                    .flex_shrink_0()
                                    .on_click(move |_, _, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.polish_style_prompt_peek_open =
                                                !st.polish_style_prompt_peek_open;
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when_some(polish_style_prompt, |el, prompt| {
                        el.child(
                            v_flex()
                                .gap_2()
                                .w_full()
                                .min_w_0()
                                .p_3()
                                .rounded_md()
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(muted_label(prompt_template_label.clone(), &theme))
                                        .child({
                                            let prompt_copy = prompt.clone();
                                            let copy_label = copy_prompt_label.clone();
                                            Button::new("copy-polish-style-prompt")
                                                .icon(IconName::Copy)
                                                .tooltip(copy_label.clone())
                                                .accessibility_label(copy_label)
                                                .small()
                                                .ghost()
                                                .on_click(move |_, _, _| {
                                                    let _ = copy_to_clipboard(&prompt_copy);
                                                })
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_sm()
                                        .text_color(theme.foreground)
                                        .child(prompt),
                                ),
                        )
                    })
                    .child(muted_label(personal_instructions, &theme))
                    .child(Input::new(&inputs.personal_prompt))
                    .child(
                        h_flex()
                            .gap_2()
                            .child({
                                let ent = state_entity.clone();
                                let inp = inputs.personal_prompt.clone();
                                Button::new("save-personal-prompt")
                                    .label(save_instructions)
                                    .small()
                                    .primary()
                                    .on_click(move |_, window, cx| {
                                        let val = inp.read(cx).value().to_string();
                                        ent.update(cx, |st, cx| {
                                            st.config.personalization.personal_style_prompt = val;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("preview-scene-btn")
                                    .label(test_preview)
                                    .small()
                                    .outline()
                                    .on_click(move |_, _, cx| {
                                        let res = ent
                                            .read(cx)
                                            .engine
                                            .preview_scene(
                                                "um hey team i wanted to let you know we shipped the local whisper support today and uh please test it out",
                                                ContextFamily::WorkChat,
                                            )
                                            .map_err(|e| e.to_string());
                                        ent.update(cx, |st, cx| {
                                            st.scene_preview_output = Some(res);
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when_some(preview_view, |el, res| {
                        el.child(match res {
                            Ok(preview_text) => div()
                                .p_2()
                                .rounded_md()
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .text_sm()
                                .text_color(theme.foreground)
                                .child(preview_text)
                                .into_any_element(),
                            Err(err) => Tag::danger().child(err).into_any_element(),
                        })
                    }),
            ),
        )
        .child(
            section(active_scene_label).child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(div())
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child({
                                        let ent = state_entity.clone();
                                        Button::new("import-scenes-btn")
                                            .label(import_label)
                                            .small()
                                            .outline()
                                            .on_click(move |_, window, cx| {
                                                if let Some(path) = rfd::FileDialog::new()
                                                    .add_filter("JSON", &["json"])
                                                    .pick_file()
                                                {
                                                    if let Ok(raw) = std::fs::read_to_string(&path) {
                                                        ent.update(cx, |st, cx| {
                                                            let existing: HashSet<String> = st
                                                                .config
                                                                .personalization
                                                                .custom_scenes
                                                                .iter()
                                                                .map(|s| s.id.clone())
                                                                .collect();
                                                            if let Ok(res) = import_custom_scenes_json(
                                                                &raw,
                                                                &existing,
                                                                || format!("custom_{}", chrono::Utc::now().timestamp_millis()),
                                                                || chrono::Utc::now().to_rfc3339(),
                                                            ) {
                                                                st.config.personalization.custom_scenes.extend(res.scenes);
                                                                st.save_config(cx, Some(window));
                                                                cx.notify();
                                                            }
                                                        });
                                                    }
                                                }
                                            })
                                    })
                                    .child({
                                        let ent = state_entity.clone();
                                        Button::new("export-scenes-btn")
                                            .label(export_label)
                                            .small()
                                            .outline()
                                            .on_click(move |_, _, cx| {
                                                let scenes = ent.read(cx).config.personalization.custom_scenes.clone();
                                                let json = serialize_custom_scenes(&scenes, None);
                                                if let Some(path) = rfd::FileDialog::new()
                                                    .set_file_name("yap-scenes.json")
                                                    .save_file()
                                                {
                                                    let _ = std::fs::write(path, json);
                                                }
                                            })
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(choice_select_row(
                                        select_scene_label,
                                        &inputs.active_scene,
                                    )),
                            )
                            .child({
                                let ent = state_entity.clone();
                                let peek_open = scene_prompt_peek_open;
                                let tooltip = if peek_open {
                                    hide_prompt_label
                                } else {
                                    peek_prompt_label
                                };
                                Button::new("peek-active-scene-prompt")
                                    .icon(if peek_open {
                                        IconName::EyeOff
                                    } else {
                                        IconName::Eye
                                    })
                                    .tooltip(tooltip.clone())
                                    .accessibility_label(tooltip)
                                    .small()
                                    .outline()
                                    .flex_shrink_0()
                                    .on_click(move |_, _, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.scene_prompt_peek_open = !st.scene_prompt_peek_open;
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when_some(active_scene_prompt, |el, prompt| {
                        el.child(
                            v_flex()
                                .gap_2()
                                .w_full()
                                .min_w_0()
                                .p_3()
                                .rounded_md()
                                .bg(theme.background)
                                .border_1()
                                .border_color(theme.border)
                                .child(
                                    h_flex()
                                        .w_full()
                                        .justify_between()
                                        .items_center()
                                        .gap_2()
                                        .child(muted_label(prompt_template_label, &theme))
                                        .child({
                                            let prompt_copy = prompt.clone();
                                            Button::new("copy-active-scene-prompt")
                                                .icon(IconName::Copy)
                                                .tooltip(copy_prompt_label.clone())
                                                .accessibility_label(copy_prompt_label)
                                                .small()
                                                .ghost()
                                                .on_click(move |_, _, _| {
                                                    let _ = copy_to_clipboard(&prompt_copy);
                                                })
                                        }),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .text_sm()
                                        .text_color(theme.foreground)
                                        .child(prompt),
                                ),
                        )
                    })
                    .when(!custom_scenes.is_empty(), |el| {
                        el.child(muted_label(my_scenes, &theme)).child(
                            v_flex().gap_2().children(custom_scenes.into_iter().map(|cs| {
                                let cid_del = cs.id.clone();
                                let ent = state_entity.clone();
                                let delete_label = delete_label.clone();
                                let is_active = active_scene_id == cs.id;
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_2()
                                    .justify_between()
                                    .items_center()
                                    .p_2()
                                    .rounded_md()
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(if is_active {
                                                        FontWeight::SEMIBOLD
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(theme.foreground)
                                                    .flex_shrink_0()
                                                    .child(cs.name),
                                            )
                                            .child(
                                                muted_label(cs.prompt_template, &theme)
                                                    .flex_1()
                                                    .min_w_0(),
                                            ),
                                    )
                                    .child(
                                        Button::new(eid("del-cs", &cid_del))
                                            .label(delete_label)
                                            .small()
                                            .ghost()
                                            .flex_shrink_0()
                                            .on_click(move |_, window, cx| {
                                                ent.update(cx, |st, cx| {
                                                    st.config
                                                        .personalization
                                                        .custom_scenes
                                                        .retain(|x| x.id != cid_del);
                                                    st.save_config(cx, Some(window));
                                                    cx.notify();
                                                });
                                            }),
                                    )
                            })),
                        )
                    })
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().w(px(180.)).child(Input::new(&inputs.new_scene_name)))
                            .child(div().flex_1().child(Input::new(&inputs.new_scene_prompt)))
                            .child({
                                let ent = state_entity.clone();
                                let n_inp = inputs.new_scene_name.clone();
                                let p_inp = inputs.new_scene_prompt.clone();
                                Button::new("add-custom-scene")
                                    .label(add_scene)
                                    .small()
                                    .primary()
                                    .on_click(move |_, window, cx| {
                                        let name = n_inp.read(cx).value().trim().to_string();
                                        let prompt = p_inp.read(cx).value().trim().to_string();
                                        if name.is_empty() || prompt.is_empty() {
                                            return;
                                        }
                                        let now = chrono::Utc::now().to_rfc3339();
                                        let id = format!("custom_{}", chrono::Utc::now().timestamp_millis());
                                        ent.update(cx, |st, cx| {
                                            st.config.personalization.custom_scenes.push(CustomScene {
                                                id: id.clone(),
                                                name,
                                                description: String::new(),
                                                prompt_template: prompt,
                                                created_at: now.clone(),
                                                updated_at: now,
                                            });
                                            st.config.personalization.active_scene_id = id;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                        n_inp.update(cx, |i, cx| i.set_value("", window, cx));
                                        p_inp.update(cx, |i, cx| i.set_value("", window, cx));
                                    })
                            }),
                    ),
            ),
        )
        .child(
            section(context_label).child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(muted_label(context_hint, &theme))
                            .child({
                                let ent = state_entity.clone();
                                Switch::new("context-adapt-switch")
                                    .checked(context_enabled)
                                    .on_change(move |checked, window, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.config.personalization.context_adaptation_enabled =
                                                *checked;
                                            st.save_config(cx, Some(window));
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .child(muted_label(mapping_multi_hint, &theme))
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .items_center()
                            .child(
                                div()
                                    .w(px(320.))
                                    .min_w(px(220.))
                                    .child(choice_select(&inputs.mapping_app)),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(muted_label(mapping_family_label, &theme))
                                    .child(
                                        div()
                                            .w(px(200.))
                                            .child(choice_select(&inputs.mapping_family)),
                                    ),
                            )
                            .child({
                                let ent = state_entity.clone();
                                let app_sel = inputs.mapping_app.clone();
                                let family_sel = inputs.mapping_family.clone();
                                let apps = installed_apps;
                                Button::new("add-app-mapping")
                                    .label(add_mapping_label)
                                    .small()
                                    .primary()
                                    .on_click(move |_, window, cx| {
                                        let Some(bundle_id) = app_sel
                                            .read(cx)
                                            .selected_value()
                                            .cloned()
                                            .filter(|id| !id.is_empty())
                                        else {
                                            return;
                                        };
                                        let family = family_sel
                                            .read(cx)
                                            .selected_value()
                                            .map_or(ContextFamily::WorkChat, |id| {
                                                ContextFamily::from_db(id.as_str())
                                            });
                                        let display_name = apps
                                            .iter()
                                            .find(|app| app.bundle_id == bundle_id)
                                            .map_or_else(
                                                || bundle_id.clone(),
                                                |app| {
                                                    if app.display_name.is_empty() {
                                                        app.bundle_id.clone()
                                                    } else {
                                                        app.display_name.clone()
                                                    }
                                                },
                                            );
                                        ent.update(cx, |st, cx| {
                                            let _ = st.engine.db.upsert_app_mapping(&AppMapping {
                                                app_identifier: bundle_id,
                                                display_name,
                                                family,
                                                custom_scene_id: None,
                                            });
                                            st.refresh_data();
                                            cx.notify();
                                        });
                                        sync_choice_select(&app_sel, None, "", window, cx);
                                    })
                            })
                            .child({
                                let ent = state_entity.clone();
                                Button::new("refresh-installed-apps")
                                    .label(refresh_apps_label)
                                    .small()
                                    .ghost()
                                    .on_click(move |_, _, cx| {
                                        ent.update(cx, |st, cx| {
                                            st.refresh_installed_apps();
                                            cx.notify();
                                        });
                                    })
                            }),
                    )
                    .when(grouped.is_empty(), |el| {
                        el.child(muted_label(no_mappings_label, &theme))
                    })
                    .children(grouped.into_iter().map(|(family, apps)| {
                        let family_title = family_labels
                            .get(&family)
                            .cloned()
                            .unwrap_or_else(|| family.display_name().to_string());
                        let remove_label = remove_label.clone();
                        let ent = state_entity.clone();
                        let theme = theme.clone();
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.muted_foreground)
                                    .child(format!(
                                        "{family_title} ({})",
                                        apps.len()
                                    )),
                            )
                            .children(apps.into_iter().map({
                                let theme = theme.clone();
                                move |m| {
                                    let ent = ent.clone();
                                    let id = m.app_identifier.clone();
                                    let remove_label = remove_label.clone();
                                    let theme = theme.clone();
                                    h_flex()
                                        .justify_between()
                                        .items_center()
                                        .p_2()
                                        .rounded_md()
                                        .bg(theme.background)
                                        .border_1()
                                        .border_color(theme.border)
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(theme.foreground)
                                                        .child(m.display_name),
                                                )
                                                .child(
                                                    muted_label(m.app_identifier, &theme)
                                                        .min_w_0(),
                                                ),
                                        )
                                        .child(
                                            Button::new(eid("del-map", &id))
                                                .label(remove_label)
                                                .small()
                                                .ghost()
                                                .on_click(move |_, _, cx| {
                                                    ent.update(cx, |st, cx| {
                                                        let _ =
                                                            st.engine.db.delete_app_mapping(&id);
                                                        st.refresh_data();
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                }
                            }))
                    })),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::active_scene_display_name;
    use yap_scenes::i18n::{I18n, Language};
    use yap_scenes::scenes::CustomScene;

    #[test]
    fn active_scene_display_name_uses_localized_builtin_label() {
        let i18n = I18n::new(Language::Ko);
        let name = active_scene_display_name("builtin_clean_dictation", &[], &i18n);
        assert_eq!(name, "받아쓰기 정리");
    }

    #[test]
    fn active_scene_display_name_prefers_custom_scene_name() {
        let i18n = I18n::new(Language::Ko);
        let custom = [CustomScene {
            id: "custom_1".to_string(),
            name: "내 장면".to_string(),
            description: String::new(),
            prompt_template: "prompt".to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let name = active_scene_display_name("custom_1", &custom, &i18n);
        assert_eq!(name, "내 장면");
    }
}

use crate::state::{AppState, DictSubTab};
use crate::views::ui::{card_box, eid, muted_label};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _, Theme};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use yap_core::dictionary_io::{export_dictionary_json, parse_dictionary_import};

pub struct DictionaryInputs {
    pub new_word: Entity<InputState>,
    pub rule_pattern: Entity<InputState>,
    pub rule_replacement: Entity<InputState>,
}

impl DictionaryInputs {
    pub fn new(state_entity: &Entity<AppState>, window: &mut Window, cx: &mut App) -> Self {
        let (placeholder_term, placeholder_wrong, placeholder_correct) = {
            let i18n = &state_entity.read(cx).i18n;
            (
                i18n.t("dictionary.placeholderTerm"),
                i18n.t("dictionary.placeholderWrong"),
                i18n.t("dictionary.placeholderCorrect"),
            )
        };
        Self {
            new_word: cx.new(|cx| InputState::new(window, cx).placeholder(placeholder_term)),
            rule_pattern: cx.new(|cx| InputState::new(window, cx).placeholder(placeholder_wrong)),
            rule_replacement: cx
                .new(|cx| InputState::new(window, cx).placeholder(placeholder_correct)),
        }
    }
}

pub fn render_dictionary(
    state_entity: &Entity<AppState>,
    inputs: &DictionaryInputs,
    cx: &mut App,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (tab, page_title, import_label, export_label, vocab_tab, corrections_tab, filter_name) = {
        let s = state_entity.read(cx);
        (
            s.dict_tab,
            s.i18n.t("dictionary.pageTitle"),
            s.i18n.t("scenes.import"),
            s.i18n.t("dictionary.exportJson"),
            s.i18n.t("dictionary.vocabularyTab"),
            s.i18n.t("dictionary.tabCorrections"),
            s.i18n.t("nav.dictionary"),
        )
    };
    let tab_ix = match tab {
        DictSubTab::Vocabulary => 0,
        DictSubTab::Corrections => 1,
    };

    v_flex()
        .gap_5()
        .w_full()
        .min_w_0()
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .flex_wrap()
                .gap_3()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.foreground)
                        .child(page_title),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child({
                            let ent = state_entity.clone();
                            Button::new("dict-import")
                                .label(import_label)
                                .small()
                                .outline()
                                .on_click(move |_, _, cx| {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter(&filter_name, &["json", "csv", "txt"])
                                        .pick_file()
                                    {
                                        if let Ok(raw) = std::fs::read_to_string(&path) {
                                            if let Ok((words, rules)) =
                                                parse_dictionary_import(&raw)
                                            {
                                                ent.update(cx, |st, cx| {
                                                    for w in words {
                                                        let _ =
                                                            st.engine.db.add_dictionary_word(&w);
                                                    }
                                                    for r in rules {
                                                        let _ = st.engine.db.add_correction_rule(
                                                            &r.pattern,
                                                            &r.replacement,
                                                        );
                                                    }
                                                    st.refresh_data();
                                                    cx.notify();
                                                });
                                            }
                                        }
                                    }
                                })
                        })
                        .child({
                            let ent = state_entity.clone();
                            Button::new("dict-export")
                                .label(export_label)
                                .small()
                                .outline()
                                .on_click(move |_, _, cx| {
                                    let st = ent.read(cx);
                                    if let Ok(json) =
                                        export_dictionary_json(&st.dictionary, &st.correction_rules)
                                    {
                                        if let Some(path) = rfd::FileDialog::new()
                                            .set_file_name("yap-dictionary.json")
                                            .save_file()
                                        {
                                            let _ = std::fs::write(path, json);
                                        }
                                    }
                                })
                        })
                        .child({
                            let ent = state_entity.clone();
                            TabBar::new("dict-subtabs")
                                .segmented()
                                .selected_index(tab_ix)
                                .on_click(move |ix, _, cx| {
                                    ent.update(cx, |st, cx| {
                                        st.dict_tab = if *ix == 0 {
                                            DictSubTab::Vocabulary
                                        } else {
                                            DictSubTab::Corrections
                                        };
                                        cx.notify();
                                    });
                                })
                                .child(Tab::new().label(vocab_tab))
                                .child(Tab::new().label(corrections_tab))
                        }),
                ),
        )
        .child(if tab == DictSubTab::Vocabulary {
            render_vocab_tab(state_entity, inputs, &theme, cx).into_any_element()
        } else {
            render_rules_tab(state_entity, inputs, &theme, cx).into_any_element()
        })
}

fn render_vocab_tab(
    state_entity: &Entity<AppState>,
    inputs: &DictionaryInputs,
    theme: &Theme,
    cx: &mut App,
) -> impl IntoElement {
    let (words, add_term, empty_vocab) = {
        let s = state_entity.read(cx);
        (
            s.dictionary.clone(),
            s.i18n.t("dictionary.addTerm"),
            s.i18n.t("dictionary.emptyVocab"),
        )
    };

    v_flex()
        .gap_4()
        .w_full()
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&inputs.new_word)))
                .child({
                    let ent = state_entity.clone();
                    let w_inp = inputs.new_word.clone();
                    Button::new("add-word-btn")
                        .label(add_term)
                        .primary()
                        .on_click(move |_, window, cx| {
                            let val = w_inp.read(cx).value().trim().to_string();
                            if val.is_empty() {
                                return;
                            }
                            ent.update(cx, |st, cx| {
                                let _ = st.engine.db.add_dictionary_word(&val);
                                st.refresh_data();
                                cx.notify();
                            });
                            w_inp.update(cx, |i, cx| i.set_value("", window, cx));
                        })
                }),
        )
        .child(
            card_box(theme).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .when(words.is_empty(), |el| {
                        el.child(muted_label(empty_vocab, theme))
                    })
                    .children(words.into_iter().map(|word| {
                        let ent = state_entity.clone();
                        let w_del = word.clone();
                        h_flex()
                            .gap_1()
                            .items_center()
                            .px_3()
                            .py_1()
                            .rounded_full()
                            .bg(theme.background)
                            .border_1()
                            .border_color(theme.border)
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(theme.foreground)
                                    .child(word.clone()),
                            )
                            .child(
                                Button::new(eid("del-word", &word))
                                    .label("×")
                                    .small()
                                    .ghost()
                                    .on_click(move |_, _, cx| {
                                        ent.update(cx, |st, cx| {
                                            let _ = st.engine.db.delete_dictionary_word(&w_del);
                                            st.refresh_data();
                                            cx.notify();
                                        });
                                    }),
                            )
                    })),
            ),
        )
}

fn render_rules_tab(
    state_entity: &Entity<AppState>,
    inputs: &DictionaryInputs,
    theme: &Theme,
    cx: &mut App,
) -> impl IntoElement {
    let (rules, add_rule, no_corrections, delete_label) = {
        let s = state_entity.read(cx);
        (
            s.correction_rules.clone(),
            s.i18n.t("dictionary.addRule"),
            s.i18n.t("dictionary.noCorrections"),
            s.i18n.t("dictionary.delete"),
        )
    };

    v_flex()
        .gap_4()
        .w_full()
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&inputs.rule_pattern)))
                .child(div().flex_1().child(Input::new(&inputs.rule_replacement)))
                .child({
                    let ent = state_entity.clone();
                    let p_inp = inputs.rule_pattern.clone();
                    let r_inp = inputs.rule_replacement.clone();
                    Button::new("add-rule-btn")
                        .label(add_rule)
                        .primary()
                        .on_click(move |_, window, cx| {
                            let pat = p_inp.read(cx).value().trim().to_string();
                            let rep = r_inp.read(cx).value().trim().to_string();
                            if pat.is_empty() || rep.is_empty() {
                                return;
                            }
                            ent.update(cx, |st, cx| {
                                let _ = st.engine.db.add_correction_rule(&pat, &rep);
                                st.refresh_data();
                                cx.notify();
                            });
                            p_inp.update(cx, |i, cx| i.set_value("", window, cx));
                            r_inp.update(cx, |i, cx| i.set_value("", window, cx));
                        })
                }),
        )
        .when(rules.is_empty(), |el| {
            el.child(card_box(theme).child(muted_label(no_corrections, theme)))
        })
        .children(rules.into_iter().map(|rule| {
            let id = rule.id;
            let ent_tog = state_entity.clone();
            let ent_del = state_entity.clone();
            let delete_label = delete_label.clone();
            h_flex()
                .justify_between()
                .items_center()
                .p_3()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.group_box)
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            Switch::new(eid("rule-sw", id))
                                .checked(rule.enabled)
                                .on_change(move |checked, _, cx| {
                                    ent_tog.update(cx, |st, cx| {
                                        let _ = st.engine.db.toggle_correction_rule(id, *checked);
                                        st.refresh_data();
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.foreground)
                                .child(format!("{}  →  {}", rule.pattern, rule.replacement)),
                        ),
                )
                .child(
                    Button::new(eid("rule-del", id))
                        .label(delete_label)
                        .small()
                        .ghost()
                        .on_click(move |_, _, cx| {
                            ent_del.update(cx, |st, cx| {
                                let _ = st.engine.db.delete_correction_rule(id);
                                st.refresh_data();
                                cx.notify();
                            });
                        }),
                )
        }))
}

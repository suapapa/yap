use gpui_kit::component::select::{SearchableVec, Select, SelectItem, SelectState};
use gpui_kit::component::{h_flex, IndexPath, Sizable as _, Theme};
use gpui_kit::*;
use yap_scenes::hotkey_labels::hotkey_parts;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceItem {
    pub id: String,
    pub title: SharedString,
}

impl SelectItem for ChoiceItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }

    fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty()
            || self.title.to_lowercase().contains(&q)
            || self.id.to_lowercase().contains(&q)
    }
}

pub fn choice_item(id: impl Into<String>, title: impl Into<SharedString>) -> ChoiceItem {
    ChoiceItem {
        id: id.into(),
        title: title.into(),
    }
}

pub fn new_choice_select(
    items: Vec<ChoiceItem>,
    selected_id: &str,
    searchable: bool,
    window: &mut Window,
    cx: &mut App,
) -> Entity<SelectState<SearchableVec<ChoiceItem>>> {
    let selected_ix = items
        .iter()
        .position(|item| item.id == selected_id)
        .map(IndexPath::new);
    cx.new(|cx| {
        SelectState::new(SearchableVec::new(items), selected_ix, window, cx).searchable(searchable)
    })
}

pub fn sync_choice_select(
    select: &Entity<SelectState<SearchableVec<ChoiceItem>>>,
    items: Option<Vec<ChoiceItem>>,
    selected_id: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let expected = selected_id.to_string();
    let current = select
        .read(cx)
        .selected_value()
        .cloned()
        .unwrap_or_default();
    if let Some(items) = items {
        select.update(cx, |sel, cx| {
            sel.set_items(SearchableVec::new(items), window, cx);
            sel.set_selected_value(&expected, window, cx);
        });
    } else if current != expected {
        select.update(cx, |sel, cx| {
            sel.set_selected_value(&expected, window, cx);
        });
    }
}

pub fn choice_select(
    state: &Entity<SelectState<SearchableVec<ChoiceItem>>>,
) -> Select<SearchableVec<ChoiceItem>> {
    Select::new(state).small()
}

pub fn choice_select_row(
    label: impl IntoElement,
    state: &Entity<SelectState<SearchableVec<ChoiceItem>>>,
) -> Div {
    h_flex()
        .gap_2()
        .flex_wrap()
        .items_center()
        .w_full()
        .min_w_0()
        .child(label)
        .child(
            div()
                .w(px(280.))
                .min_w(px(200.))
                .flex_shrink_0()
                .child(choice_select(state)),
        )
}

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

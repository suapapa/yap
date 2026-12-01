use gpui_kit::component::empty::{
    Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use gpui_kit::component::form::{Field, Form};
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants as _};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::select::{SearchableVec, Select, SelectItem, SelectState};
use gpui_kit::component::{h_flex, v_flex, Icon, IconName, IndexPath, Sizable as _, Theme};
use gpui_kit::prelude::FluentBuilder as _;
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
    label: impl Into<SharedString>,
    state: &Entity<SelectState<SearchableVec<ChoiceItem>>>,
) -> Form {
    Form::horizontal().label_width(px(160.)).child(
        Field::new().label(label.into()).items_center().child(
            div()
                .w(px(280.))
                .min_w(px(200.))
                .flex_shrink_0()
                .child(choice_select(state)),
        ),
    )
}

pub fn muted_label(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_xs()
        .text_color(theme.muted_foreground)
        .child(text.into())
}

pub fn page_header(
    title: impl Into<SharedString>,
    description: Option<SharedString>,
    theme: &Theme,
) -> Div {
    v_flex()
        .gap_1()
        .w_full()
        .min_w_0()
        .child(
            div()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .text_color(theme.foreground)
                .child(title.into()),
        )
        .when_some(description, |el, desc| {
            el.child(muted_label(desc, theme).w_full().min_w_0())
        })
}

/// Outlined section container — preferred replacement for hand-rolled cards.
pub fn section(title: impl IntoElement) -> GroupBox {
    GroupBox::new().outline().w_full().min_w_0().title(title)
}

/// Filled surface without a title (stats, compact chips).
pub fn surface() -> GroupBox {
    GroupBox::new().fill().w_full().min_w_0()
}

pub fn empty_state(title: impl Into<SharedString>, description: Option<SharedString>) -> Empty {
    let mut header = EmptyHeader::new()
        .media(
            EmptyMedia::new()
                .with_variant(EmptyMediaVariant::Icon)
                .child(Icon::new(IconName::Inbox)),
        )
        .title(EmptyTitle::new().child(title.into()));
    if let Some(desc) = description {
        header = header.description(EmptyDescription::new().child(desc));
    }
    Empty::new().header(header)
}

pub fn eid(prefix: &str, key: impl std::fmt::Display) -> ElementId {
    ElementId::Name(SharedString::from(format!("{prefix}-{key}")))
}

pub fn keycap_row(combo: &str, _theme: &Theme) -> Div {
    let parts = hotkey_parts(combo);
    if parts.is_empty() {
        return h_flex().child(Kbd::label("—"));
    }
    h_flex()
        .gap_1()
        .items_center()
        .children(parts.into_iter().map(|part| Kbd::label(part).outline()))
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

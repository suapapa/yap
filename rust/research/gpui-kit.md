# Research: `gpui-kit` 0.12.0 & `gpui-component` 0.12.0 (Primary Source)

Source: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-kit-0.12.0/src/lib.rs` and `gpui-component-0.12.0/src/`.

## Entry Point & Initialization
- `gpui_kit::application()` -> `gpui_platform::application()` (re-export of GPUI `Application`).
- `gpui_kit::assets::Assets` -> `gpui_kit_assets::Assets` (pass `.with_assets(gpui_kit::assets::Assets)` to `application()`).
- `gpui_kit::init(cx)` -> calls `gpui_component::init(cx)` (which initializes `Theme`, `GlobalState`, `Root`, `gpui_base`, `input`, `list`, `menu`, `popover`, `tooltip`, etc.).
- `gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| MyView::new(window, cx)))` wraps the view in `gpui_base::Root`.

## Theme
- `use gpui_kit::component::{ActiveTheme, Theme, ThemeMode};`
- `cx.theme()` returns `&Theme` (`Theme` derefs to `ThemeColor`: `.background`, `.foreground`, `.muted`, `.muted_foreground`, `.border`, `.primary`, `.primary_foreground`, `.secondary`, `.secondary_foreground`, `.accent`, `.danger`, `.success`, `.warning`, `.card`, `.sidebar`, etc.).
- `Theme::change(ThemeMode::Dark | ThemeMode::Light, None, cx)` or `Theme::sync_system_appearance(Some(window), cx)`.

## Widgets Verified in `gpui-component 0.12.0`
- `Button::new(id).label("...").primary()/.ghost()/.outline()/.danger()/.small()/.icon(IconName::...).on_click(|ev, window, cx| ...)` (`gpui_kit::component::button::{Button, ButtonVariants}`).
- `Switch::new(id).checked(bool).label("...").on_change(|checked: &bool, window, cx| ...)` (`gpui_kit::component::switch::Switch`).
- `InputState::new(window, cx)` + `Input::new(&state)` (`gpui_kit::component::input::{Input, InputState}`).
- `TabBar::new(id).segmented().selected_index(ix).on_click(|ix: &usize, window, cx| ...).child(Tab::new().label("..."))` (`gpui_kit::component::tab::{TabBar, Tab}`).
- `Label::new("...").secondary()` (`gpui_kit::component::label::Label`).
- `Tag::primary().small()...` / `Badge::new().dot()` (`gpui_kit::component::{tag::Tag, badge::Badge}`).
- `Kbd::new(...)` (`gpui_kit::component::kbd::Kbd`).
- `TextView::markdown(id, text).selectable(true)` (`gpui_kit::component::text::TextView`) for Ask panel markdown rendering.
- `Icon::new(IconName::...)` (`gpui_kit::component::{Icon, IconName}`).
- `ScrollableElement` (`div().overflow_y_scrollbar()`) via `gpui_kit::component::scroll::ScrollableElement`.

## Floating Windows (Capsule & Ask Panel)
- `WindowOptions { kind: WindowKind::PopUp, window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(w), px(h)), cx))), titlebar: None, is_movable: true, focus: ..., show: true, ..Default::default() }`.
- Note: `gpui_kit::open_window` returns `Result<(AnyWindowHandle, Entity<V>)>`, which can be stored to update or close the floating window via `handle.update(cx, |_, window, cx| window.remove_window())`.

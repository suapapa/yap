# GPUI & `gpui-kit 0.12.0` UI Guide

`crates/yap-app` builds a native GPU-rendered desktop UI with `gpui-kit = "0.12.0"` (which bundles `gpui`, `gpui-base`, `gpui-component`, and `gpui-kit-assets`).

---

## App Bootstrap & Window Architecture

In `crates/yap-app/src/main.rs`:
1. Parse `--version` / `-V` early (before initializing audio/DB/UI).
2. Initialize `tracing_subscriber` (`RUST_LOG`, default `INFO`) and `YapEngine::initialize()`.
3. Build `gpui_kit::application().with_assets(...)`, register `Application::on_reopen` (Dock click restores main window via `ensure_main_window`), then `.run(|cx| { ... })`.
4. Call `gpui_kit::init(cx)` before creating any `gpui-component` widget or reading `cx.theme()`.
5. Create the single reactive state entity `Entity<AppState>` (`cx.new(|_| AppState::new(Arc::clone(&engine)))`) and stash it for the reopen handler.
6. Keep `TrayHandle` alive for the entire app lifetime (currently moved into the `CoreEvent` async task via `let _keep_tray = _tray_guard;`). Dropping it removes the macOS menu bar icon.
7. Manage `GlobalHotKeyManager` on the main thread (`sync_global_hotkeys` re-registers whenever `CoreEvent::ConfigUpdated` arrives).

### Three Window Types

| Window | View | How Opened | Key Options / Behavior |
| --- | --- | --- | --- |
| **Main Window** | `MainWindowView` | `gpui_kit::open_window(...)` | `1040×720` (min `840×580`), wrapped in `gpui_base::Root`. Re-opened/activated via tray `Show Yap` and Dock icon (`Application::on_reopen` → `ensure_main_window`). |
| **Floating Capsule** | `CapsuleView` | **`cx.open_window(...)` directly** | `350×60` bottom-center `WindowKind::PopUp`, `focus: false`, `WindowBackgroundAppearance::Transparent`. Auto-hides on `Idle` (after 2500 ms if an alert is showing). |
| **Floating Ask Panel** | `AskPanelView` | `gpui_kit::open_window(...)` | `520×380` centered `WindowKind::PopUp`, `focus: true`. Streams Markdown via `TextView::markdown("ask-md-view", ask.answer).selectable(true)`. |

> **Important Capsule Detail**: `open_capsule_window` intentionally uses `cx.open_window` instead of `gpui_kit::open_window` because `gpui_base::Root` paints an opaque background that breaks the transparent floating pill. Because it bypasses `Root`, it must manually call `window.set_rem_size(cx.theme().font_size)` and `configure_floating_panel(window, true)`.

---

## State Management & Views

### `AppState` (`crates/yap-app/src/state.rs`)
`AppState` holds:
- `engine: Arc<YapEngine>` and cached `config: AppConfig`
- `i18n: I18n` (`Language::from_code(&config.ui_language)`)
- Navigation tabs (`ActiveTab`, `ModelsSubTab`, `DictSubTab`)
- Live pipeline telemetry (`pipeline_state`, `voice_mode`, `recording_started_at`, `waveform_bars: [f32; 16]`, `alert`, `hotkey_error`)
- SQLite snapshots (`history`, `stats`, `dictionary`, `correction_rules`, `app_mappings`), refreshed via `st.refresh_data()`
- `AskSession` and transient test/preview feedback (`stt_test_status`, `llm_test_status`, `scene_preview_output`, `status_banner`)

All views (`MainWindowView`, `CapsuleView`, `AskPanelView`) call `cx.observe(&state, |_, _, cx| cx.notify()).detach()` in `new()` so any `state.update(cx, |st, cx| { ...; cx.notify(); })` re-renders affected windows.

Mutating config from UI always goes through `st.save_config(cx, Some(window))`, which:
1. Updates `st.i18n` language
2. Calls `apply_theme(st.config.theme, window, cx)` (`Light`, `Dark`, or `Theme::sync_system_appearance`)
3. Persists via `engine.update_config(...)` (which also emits `CoreEvent::ConfigUpdated` to re-sync hotkeys)

### Main Window Views (`crates/yap-app/src/views/`)
`MainWindowView` owns persistent `Entity<InputState>` structs (`ModelsViewInputs`, `history_search`, `PersonalizationInputs`, `DictionaryInputs`) so text fields retain state across renders and tab switches, while individual tab renderers are plain functions taking `(&Entity<AppState>, &Inputs, &mut App)`:

- `home.rs`: Quick Start/Stop Dictation, Ask & Translate buttons, i18n shortcut guide card with keycaps (`ui::shortcut_badge`), 4 stat cards, 20-week heatmap (`yap_scenes::heatmap`), recent 5 transcripts with copy button.
- `models.rs`: Segmented `STT` / `LLM` subtabs, local + BYOK preset buttons, quick local Whisper presets (`whisper.cpp :8080`, `speaches :8000`, `mlx-audio :8000`), searchable Input Language `Select` + quick chips (`Auto`, `한국어`, `English`, `日本語`, `中文`), masked Keychain API key inputs (`Input::new(...).mask_toggle()`), Save & Test Connection buttons.
- `history.rs`: Search input, mode filter (`All`/`Dictation`/`Ask`/`Translate`), Copy, Retry (when `has_audio`), Delete, Clear All.
- `personalization.rs`: `PolishStyle` selector, personal instructions, live LLM preview button, built-in & custom scenes with JSON import/export (`rfd::FileDialog`), context adaptation switch & per-app `AppMapping` CRUD.
- `dictionary.rs`: `Vocabulary` & `Correction Rules` subtabs, import (`.json`/`.csv`/`.txt`) & JSON export via `rfd::FileDialog`.
- `settings.rs`: `HotkeyMode` (`Hold`/`Toggle`), per-mode shortcut dropdowns for Dictation / Ask / Translate (`Fn` / `Fn+Space` / `Fn+LeftShift` / `⌥+Space` / `⌥+LeftShift`, conflict swaps + restore defaults), `OutputMode`, selected-text & capsule auto-hide switches, translation target language, microphone picker, theme, UI language (`ko`/`en`), and macOS permission status/shortcut buttons.
- `ui.rs`: Shared helpers `page_header`, `section` / `surface` (`GroupBox`), `empty_state`, `muted_label`, `keycap_row` (`Kbd`), `shortcut_badge`, `choice_select_row` (`Form`/`Field`), and `eid(prefix, key)` for unique GPUI `ElementId` generation inside `.children(...)` iterators.
- Main navigation uses `Sidebar` / `SidebarGroup` / `SidebarMenuItem` (Workspace / Voice / App groups).
- Settings tab uses the `gpui-kit` `Settings` framework (`SettingPage` / `SettingGroup` / `SettingItem` / `SettingField`) with a persistent `SettingsState`.

---

## Common `gpui-kit 0.12.0` Pitfalls & Conventions

- **Trait imports**: Import extension traits with `_` aliases (`ActiveTheme as _`, `ButtonVariants as _`, `Selectable as _`, `Sizable as _`, `Disableable as _`, `ScrollableElement as _`, `FluentBuilder as _`).
- **Unique element IDs**: Always use `eid("prefix", unique_key)` for `Button::new(...)` / `Switch::new(...)` inside loops to avoid ID collisions.
- **Input synchronization**: When switching STT/LLM presets, explicitly update `Entity<InputState>` via `inp.set_value(val, window, cx)` so inputs stay in sync with `AppConfig` and Keychain values.
- **Avoid blocking the UI thread in new code**: Existing handlers for `test_stt`, `test_llm`, `preview_scene`, `retry_history_entry` (calling `engine.runtime.block_on`) and `rfd::FileDialog` run synchronously inside `on_click`. For new network or long-running UI operations, dispatch to `engine.runtime` or `cx.background_executor()` and deliver results back via `cx.spawn` / `CoreEvent`.
- **i18n**: Use `s.i18n.t("section.key")` and keep `crates/yap-scenes/locales/en.json` and `ko.json` in sync when adding new localized strings. Note that some labels in `views/` are still inline English strings; new user-facing copy should prefer i18n keys where practical.

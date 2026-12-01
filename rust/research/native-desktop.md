# Research: `tray-icon` 0.19.3 & `global-hotkey` 0.7.0 (Primary Source)

Source: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tray-icon-0.19.3/src/lib.rs` and `global-hotkey-0.7.0/src/lib.rs`.

## `tray-icon` 0.19.3
- Must be created on the main thread after the macOS NSApplication event loop is initialized (inside `gpui_kit::application().run(|cx| { ... })`).
- `tray_icon::TrayIconBuilder::new().with_menu(Box::new(menu)).with_icon(icon).with_icon_as_template(true).with_tooltip("Yap").build()?`.
- `tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem, MenuEvent}` (`muda` re-exported as `tray_icon::menu`).
- `MenuEvent::receiver().try_recv()` can be polled or bridged via `MenuEvent::set_event_handler(Some(move |ev| { let _ = tx.send_blocking(ev); }))` into GPUI's `async_channel`!
- Keep the `TrayIcon` instance alive for the lifetime of the app (store in a global or `AppState`).

## `global-hotkey` 0.7.0
- `GlobalHotKeyManager::new()?`
- `HotKey::new(Some(Modifiers), Code)`
- `GlobalHotKeyEvent::set_event_handler(Some(move |ev| ...))` forwards `Pressed` / `Released` events to `yap-core`'s hotkey router.
- Note: On macOS, `Fn` / `Fn+Space` / `Fn+LeftShift` are NOT standard `global-hotkey` shortcuts; they are handled by `native_macos.rs` via `CGEventTap` (ported from `../opentypeless/src-tauri/src/native_hotkey.rs`), while standard shortcuts (`Cmd+Shift+Space`, `Option+Space`, etc.) use `global-hotkey`.

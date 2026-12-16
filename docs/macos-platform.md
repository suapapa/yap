# macOS Native Platform Layer

Yap targets **macOS 13+ (Apple Silicon primary)** and uses direct macOS frameworks (`CoreGraphics`, `CoreFoundation`, `ApplicationServices`, `AppKit`, `Speech`) where cross-platform crates hit macOS limitations. Non-macOS targets compile cleanly via `#[cfg(not(target_os = "macos"))]` fallbacks.

---

## 1. Global Hotkeys (`crates/yap-core/src/hotkey.rs` & `crates/yap-app/src/main.rs`)

Hotkeys are split into two paths because macOS `Fn` combos cannot be registered with `global-hotkey`:

- **Native `CGEventTap` path (`NativeHotkeyController`)**: Handles `Fn`, `Fn+Space`, `Fn+LeftShift`, and `Option+LeftShift` on a dedicated `std::thread` running `CFRunLoopRun()`.
  - Listens for `KCG_EVENT_KEY_DOWN`, `KCG_EVENT_KEY_UP`, and `KCG_EVENT_FLAGS_CHANGED`.
  - `Option+LeftShift` must use this path: Carbon/`global-hotkey` cannot reliably fire when the primary key is Shift (modifier-only chord).
  - Automatically re-enables the tap via `CGEventTapEnable(tap, true)` if macOS disables it due to timeout (`0xFFFF_FFFE`) or user input (`0xFFFF_FFFF`).
  - If `CGEventTapCreate` returns null (missing Input Monitoring / Accessibility permission), it frees `TapContext`, returns a non-fatal error string emitted via `CoreEvent::HotkeyError`, and does **not** panic.
- **Standard shortcut path (`global-hotkey`)**: Handles combinations like `Option+Space` or `Cmd+Shift+...` on the **GPUI main thread** in `crates/yap-app/src/main.rs` (`sync_global_hotkeys`). `parse_global_hotkey` returns `None` for native bindings (`Fn*`, `Option+LeftShift`) so the two systems never double-fire.

---

## 2. Text Delivery & Selection Capture (`output.rs`, `selection.rs`)

> **Critical Rule — Why `enigo` Is Disabled on macOS**:
> `enigo` calls macOS HIToolbox APIs (`TISCopyCurrentKeyboardInputSource`, etc.) that trigger a fatal main-thread assertion (`dispatch_assert_queue`) when invoked from Tokio worker threads. Therefore `crates/yap-core/Cargo.toml` gates `enigo` behind `[target.'cfg(not(target_os = "macos"))'.dependencies]`. **Never re-enable `enigo` on macOS.**

### Text Output (`crates/yap-core/src/output.rs`)
`deliver_text(text, mode)` supports three modes:
1. `OutputMode::CopyOnly`: Copies via `arboard::Clipboard`.
2. `OutputMode::ClipboardPaste`: Checks `is_accessibility_trusted()`. If denied, falls back to clipboard (`"copied_fallback"`). Otherwise copies text, sleeps 25 ms, posts `Cmd+V` via `CoreGraphics` (`send_macos_command_key(KVK_ANSI_V)`), then restores the previous clipboard text on a background thread after 250 ms.
3. `OutputMode::AutoKeyboard` *(default)*: Checks `is_accessibility_trusted()` (fallback `"copied_fallback"`). On macOS, types via `type_unicode_macos(text)` using `CGEventSourceCreate(KCG_EVENT_SOURCE_STATE_PRIVATE)` + `CGEventCreateKeyboardEvent` + `CGEventKeyboardSetUnicodeString` + `CGEventPost(KCG_HID_EVENT_TAP, ...)`. Falls back to `paste_via_clipboard` if typing fails.

**UTF-16 Chunking Invariant**:
- macOS `CGEventKeyboardSetUnicodeString` truncates long buffers, so `utf16_chunks()` splits text into chunks of at most **20 UTF-16 code units** while never splitting a surrogate pair (`ch.encode_utf16`).
- All `CGEventRef` / `CGEventSourceRef` pointers are wrapped in RAII `OwnedCf` (`CFRelease` on `Drop`).
- Verified by unit tests `utf16_chunks_preserve_surrogate_pairs_and_limit` and `command_key_events_build_on_background_thread`.

### Selected-Text Capture (`crates/yap-core/src/selection.rs`)
`capture_selected_text()` runs inside `tokio::task::spawn_blocking`:
1. Returns `None` immediately if `!is_accessibility_trusted()`.
2. Reads current clipboard text; if clipboard has no text **and** `cb.get_image().is_ok()`, aborts (`None`) so user images on the clipboard are never clobbered.
3. Writes a unique sentinel (`__yap_sel_<uuid>__`), posts `Cmd+C` (`KVK_ANSI_C`), waits 65 ms, reads clipboard, then restores previous text (or clears clipboard if sentinel remains).
4. Returns `Some(text)` only if clipboard changed from the sentinel to non-empty text.

---

## 3. Apple Speech Recognition (`crates/yap-core/src/stt/apple_speech.rs`)

- `crates/yap-core/build.rs` links `Speech.framework` (`cargo:rustc-link-lib=framework=Speech`) on macOS.
- Uses `objc2` (`msg_send!`, `autoreleasepool`) and `block2::RcBlock` to call `SFSpeechRecognizer` and `SFSpeechURLRecognitionRequest`.
- `connect()` checks `check_apple_speech_availability(language)` and triggers `requestAuthorization:` if status is `NotDetermined`.
- `disconnect()` writes accumulated 16 kHz PCM16 audio to a temporary WAV file in `std::env::temp_dir()`, transcribes via `SFSpeechURLRecognitionRequest` inside `spawn_blocking` (60 s timeout), and deletes the temp file.

---

## 4. Frontmost App Detection (`crates/yap-core/src/app_detector.rs`)

- Queries `NSWorkspace.sharedWorkspace.frontmostApplication` via `objc2` inside an `autoreleasepool` for `bundleIdentifier` and `localizedName`.
- Matches user overrides in SQLite `app_mappings` first (case-insensitive by `bundle_id` or `app_name`), then falls back to `builtin_family_for_bundle` heuristics (`Email`, `WorkChat`, `PersonalChat`, `PromptOrCode`, `Document`, `ProjectManagement`, `General`).

---

## 5. Floating Panels (`crates/yap-app/src/main.rs`)

`configure_floating_panel(window, transparent_pill)` extracts `AppKitWindowHandle::ns_view` via `raw-window-handle`, fetches `[ns_view window]`, and sets:
- `setHidesOnDeactivate: NO` (stays visible while dictating into other apps)
- `setMovableByWindowBackground: YES`
- `setHasShadow: NO` (when `transparent_pill == true`, avoiding rectangular window shadow behind the rounded capsule)
- `orderFrontRegardless`

---

## 6. Permissions, Info.plist & Entitlements

`crates/yap-core/src/permissions.rs` checks and requests macOS TCC permissions:

- **Accessibility** — `AXIsProcessTrusted()` / `AXIsProcessTrustedWithOptions(prompt)` for typing, paste, and selected-text capture. Opening System Settings alone does **not** insert Yap into the list; the prompt API must run first.
- **Input Monitoring** — `CGPreflightListenEventAccess()` / `CGRequestListenEventAccess()` for the `Fn` `CGEventTap`. This is **separate** from Accessibility; denying Input Monitoring breaks Fn even when Accessibility is green.
- Deep links (`x-apple.systempreferences:...`) for Accessibility (`Privacy_Accessibility`), Microphone (`Privacy_Microphone`), Speech Recognition (`Privacy_SpeechRecognition`), and Input Monitoring (`Privacy_ListenEvent`).

Settings → macOS Permissions shows live status tags for Accessibility and Input Monitoring. After granting Input Monitoring, the **Open System Settings** button also calls `YapEngine::retry_native_hotkeys()` so the Fn tap can be installed without restarting the app.

Bundle metadata lives in `packaging/macos/`:
- `Info.plist.in`: Sets `LSMinimumSystemVersion = 13.0`, `NSMicrophoneUsageDescription`, `NSSpeechRecognitionUsageDescription`, `NSAppleEventsUsageDescription`.
- `Entitlements.plist`: Grants `com.apple.security.device.audio-input` and `com.apple.security.automation.apple-events` (Hardened Runtime compatible).

> Note: When running unbundled (`cargo run -p yap-app`), macOS attributes TCC permissions (Microphone, Accessibility, Input Monitoring) to the parent terminal app rather than `dev.homin.yap`. Test real permission flows using `make app && make run` (`dist/Yap.app`).

### Signing-certificate changes & stale TCC

macOS TCC rows for Accessibility / Input Monitoring are bound to the **code requirement** (certificate subject), not just the bundle id. Switching from `Apple Development: …` to `Developer ID Application: …` (or changing Team ID) leaves System Settings toggles that look “on” for the old signature while `AXIsProcessTrusted()` / `CGPreflightListenEventAccess()` stay false for the newly signed binary — Yap correctly shows yellow. Toggles may also refuse to stay off because TCC keeps relaunching/matching the orphaned entry.

Reset and re-grant after any signing-identity change:

```sh
tccutil reset Accessibility dev.homin.yap
tccutil reset ListenEvent dev.homin.yap
# Also clear leftover grants from the pre-rename bundle id, if present:
tccutil reset Accessibility io.yap.desktop
tccutil reset ListenEvent io.yap.desktop
# Quit Yap completely, reopen the Developer ID–signed Yap.app, then allow both prompts.
```

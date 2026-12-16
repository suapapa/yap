# Architecture

Yap is a single-process native desktop voice-to-text application structured as a three-crate Cargo workspace with strictly acyclic dependencies:

```text
crates/yap-scenes  (pure domain logic, zero OS/UI/network dependencies)
        ▲
crates/yap-core    (engine, Tokio runtime, audio, STT/LLM, SQLite, Keychain, macOS FFI)
        ▲
crates/yap-app     (GPUI + gpui-kit 1.0.0 UI, tray icon, global-hotkey manager)
```

`rust/units/scenes-rs` is excluded from `[workspace].members` in `Cargo.toml` and is kept only as a historical `rust-anything` verification artifact.

---

## Crate Responsibilities

### `crates/yap-scenes`
Pure, deterministic logic safe to unit-test without OS permissions or network:
- `scenes.rs`: 7 `BUILTIN_SCENES`, 9 context-family `SYSTEM_SCENES` (`system_{family}`), `CustomScene` model, JSON import/export (`import_custom_scenes_json`, `serialize_custom_scenes`), reserved ID guards, length sanitization (`MAX_SCENES = 100`).
- `shortcut_rules.rs`: `ShortcutBinding`, `validate_shortcut`, `native_shortcut_error_key` (`Fn` on macOS, `RightAlt` on Windows).
- `hotkey_labels.rs`: Display formatting for keycaps (`Command` → `⌘`, `Option` → `⌥`, `LeftShift` → `Left Shift`).
- `heatmap.rs`: Sunday-aligned 20-week activity grid (`build_heatmap`, 5 intensity levels `0..=4`).
- `waveform.rs`: RMS-to-dB normalized bar level (`waveform_level`, clamping `-60..=-12 dB` into `0.0..=1.0`).
- `i18n.rs`: Compile-time embedded `locales/en.json` and `locales/ko.json`, dotted-key lookup (`I18n::t`, `I18n::t_args`) with English fallback.

### `crates/yap-core`
Owns all non-UI state, background runtimes, persistence, and OS integrations:
- `engine.rs`: `YapEngine` facade — owns the Tokio runtime, `RwLock<AppConfig>`, `Database`, `CredentialStore`, `Pipeline`, `reqwest::Client`, `NativeHotkeyController`, and `async_channel` event pair (`events_tx`, `events_rx`).
- `pipeline.rs`: `Pipeline` state machine managing active recording sessions, audio accumulation, STT transcription, correction rules, LLM polishing/Ask streaming, text delivery, and history recording.
- `events.rs`: `PipelineState`, `VoiceMode`, `CapsuleAlert`, `CoreEvent`.
- `config.rs`: `AppConfig`, `PersonalizationConfig`, `HotkeyConfig`, `STT_PRESETS`, `LLM_PRESETS`, atomic `load_config` / `save_config`.
- `storage.rs`: SQLite `Database` (`rusqlite` bundled), CRUD for history, audio blobs, dictionary, correction rules, app mappings, and `stats_snapshot` (CJK-aware `count_words` + daily streak calculation).
- `credentials.rs`: `CredentialStore` backed by macOS Keychain (`keyring` with `apple-native`) + in-memory cache.
- `audio.rs`: `cpal` capture thread, mono downmix, linear resampling to `TARGET_SAMPLE_RATE = 16_000`, PCM16 WAV encoding.
- `stt/` & `llm/`: Provider traits, presets, prompt construction (see [`providers.md`](providers.md)).
- `app_detector.rs`, `hotkey.rs`, `output.rs`, `permissions.rs`, `selection.rs`: Native OS layer (see [`macos-platform.md`](macos-platform.md)).
- `personalization.rs`, `dictionary_io.rs`, `language_variants.rs`, `voice_intent.rs`: Prompt & post-STT text helpers.
- `error.rs`: `AppError` (`thiserror`).

### `crates/yap-app`
Thin native GUI shell (`[[bin]] name = "yap"`):
- `main.rs`: Initializes `YapEngine`, GPUI `Application`, `TrayHandle`, `GlobalHotKeyManager`, main/floating windows, and `async_channel` event bridges.
- `state.rs`: Reactive `AppState` GPUI entity (`Entity<AppState>`) mirroring config, pipeline state, waveform ring buffer (`[f32; 16]`), Ask session, and SQLite snapshots.
- `tray.rs`: Menu bar icon (procedural 22×22 RGBA template mic icon) and `TrayAction` menu events.
- `views/`: `MainWindowView`, `CapsuleView`, `AskPanelView`, 6 tab renderers, and `ui.rs` layout helpers (see [`ui-gpui.md`](ui-gpui.md)).

---

## Threading & Concurrency Model

Yap keeps GPUI and Tokio strictly decoupled to avoid executor conflicts and macOS main-thread violations:

| Thread / Runtime | Owner | Responsibility |
| --- | --- | --- |
| **GPUI Main Thread** | `gpui_kit::application().run` | All rendering, `AppState` mutations, `Window` lifecycle, `TrayIcon`, `GlobalHotKeyManager` |
| **Tokio Multi-Thread Runtime** (4 workers) | `YapEngine::runtime` | `Pipeline` async lifecycle, HTTP STT/LLM calls, SSE streaming, `spawn_blocking` for selection capture & Apple Speech |
| **Audio Capture Thread** (per session) | `AudioCaptureHandle` | Runs `cpal` input stream, downmixes/resamples to 16 kHz PCM16, emits `CoreEvent::AudioLevel` |
| **macOS Event Tap Thread** (long-lived) | `NativeHotkeyController` | Runs `CFRunLoopRun()` with `CGEventTap` for `Fn` / `Fn+Space` / `Fn+LeftShift` |

**Cross-thread bridges** (all via `async_channel::unbounded`):
1. `YapEngine` → GPUI: `CoreEvent` channel (`engine.events_rx`) consumed in a `cx.spawn` loop in `crates/yap-app/src/main.rs`.
2. `TrayIcon` (`MenuEvent`) → GPUI: `TrayAction` channel (`tray_rx`).
3. `GlobalHotKeyEvent` → GPUI → `YapEngine::handle_hotkey_event`: pressed/released ID channels (`ghk_rx`, `ghk_rel_rx`).

---

## Voice Pipeline State Machine

Defined in `crates/yap-core/src/events.rs` and driven by `crates/yap-core/src/pipeline.rs`:

```text
Idle ──► Preparing ──► Recording ──► Transcribing ──► Polishing ──► Outputting ──► Idle
  ▲          │             │              │               │
  └──────────┴─────────────┴──────────────┴───────────────┘  (cancel or error -> Idle + CapsuleAlert)
```

Key transitions and invariants:
- **`Preparing`**: Detects frontmost app (`detect_frontmost_context`), starts `AudioCaptureHandle` immediately (so Hold-to-talk shows waveform before slow STT connect), then creates and connects the `SttProvider`. Selected text is **not** captured here.
- **Early release race (`cancel_before_record`)**: In `HotkeyMode::Hold`, if the user releases the hotkey while `Preparing` **or** while start is still in-flight (`Idle`), `YapEngine` calls `pipeline.request_stop_while_preparing()`. `Pressed` clears the flag via `clear_stop_while_preparing()`; `start_recording` never clears it itself and aborts at checkpoints with `swap(false, SeqCst)`. Toggle / Home while `Preparing` also cancels.
- **`Recording`**: `AudioCaptureHandle` appends 16 kHz mono `i16` samples into `ActiveSession.pcm_samples` and pushes `CoreEvent::AudioLevel`. `cancel_recording()` tears down capture and returns to `Idle` without transcribing.
- **Stop path**: Stops capture, waits ~60 ms, optionally captures selected text (`capture_selected_text` — after hotkey modifiers are released), then enters `Transcribing`.
- **`Transcribing`**: Converts accumulated PCM16 samples to little-endian bytes, calls `stt_provider.send_audio(&bytes)` then `stt_provider.disconnect()`. (All current STT providers are batch-on-disconnect; `CoreEvent::PartialTranscript` is reserved for future streaming STT.)
- **Post-STT processing**: Applies enabled `CorrectionRule`s (`apply_correction_rules`), resolves `VoiceIntent` and app-mapped custom scene, optionally encodes 16 kHz PCM16 WAV for retry (`save_recording_audio`).
- **Ask branch (`VoiceMode::Ask`)**: Emits `CoreEvent::AskStarted`, streams chunks via `CoreEvent::AskChunk` into the floating `AskPanelView`, saves history, emits `CoreEvent::AskCompleted` + `CoreEvent::HistoryUpdated`, returns to `Idle` (skips `Outputting`).
- **Dictation / Translate branch**: Runs `LlmProvider::polish` when `(polish_enabled && polish_style != Off) || intent.is_translation() || selected_text.is_some()`. If LLM polishing fails, logs a warning, emits a `CapsuleAlert`, and **falls back to the corrected raw transcript** instead of losing speech.
- **`Outputting`**: Calls `deliver_text(&final_text, cfg.output_mode)`, writes history + optional WAV blob, prunes history (`history_max_entries`, `history_retention_days`), emits `TranscriptCompleted` + `HistoryUpdated`, returns to `Idle`.

---

## Local Persistence Layout

All local files live under `directories::ProjectDirs::from("dev", "homin", "yap").data_dir()`:
- On macOS: `~/Library/Application Support/dev.homin.yap/`

On first launch after the identity rename, Yap migrates once (best-effort):
- App data: `~/Library/Application Support/io.yap.yap/` → `dev.homin.yap/` (`config.json`, `yap.db`)
- Keychain: service `io.yap.desktop` → `dev.homin.yap` (accounts `stt:<provider>` / `llm:<provider>`)

Migration skips when the new location already has data, so it never overwrites a newer install.

| Store | Location | Notes |
| --- | --- | --- |
| **Config** | `<data_dir>/config.json` | JSON (`AppConfig` with `#[serde(default)]`). Written atomically via `config.json.tmp` + `fs::rename`. |
| **SQLite DB** | `<data_dir>/yap.db` | Bundled `rusqlite` with `PRAGMA foreign_keys = ON`. |
| **API Keys** | macOS Keychain | Service `"dev.homin.yap"`, accounts `"stt:<provider>"` and `"llm:<provider>"`. Never written to disk files. |

### SQLite Tables (`crates/yap-core/src/storage.rs`)
1. `history`: `id`, `created_at` (RFC 3339 UTC), `context_label`, `context_family`, `provider_kind`, `raw_text`, `polished_text`, `language`, `duration_ms`, `mode`, `answer_text`, `output_status`, `output_error`.
2. `history_audio`: `history_id` (`PRIMARY KEY REFERENCES history(id) ON DELETE CASCADE`), `wav_bytes` (`BLOB`, 16 kHz mono PCM16 WAV for `retry_history_entry`).
3. `dictionary`: `id`, `word` (`UNIQUE`).
4. `correction_rules`: `id`, `pattern`, `replacement`, `enabled` (`0`/`1`).
5. `app_mappings`: `app_identifier` (`PRIMARY KEY`), `display_name`, `family`, `custom_scene_id`.

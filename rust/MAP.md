# Yap Port Map

Goal: Port `../opentypeless` to a pure Rust + GPUI (`gpui-kit 0.12.0`) desktop app in `/Users/suapapa/ws/yap`, removing all OpenTypeless cloud/SaaS services and keeping local-first + BYOK models.

## Waves & Units

| Wave | Unit / Crate | Status | Notes |
| --- | --- | --- | --- |
| Wave 0 | Workspace, ADRs, Research (`gpui-kit`, `native-desktop`) | `done` | `gpui-kit 0.12.0` smoke-checked on macOS |
| Wave 1 | `rust/units/scenes-rs` (`src/lib/scenes/`) | `done` | `rust-anything gate` PASSED (835/835 recorded + 98 fresh + 50 perturbed) |
| Wave 1 | `crates/yap-scenes` | `done` | Scenes, shortcut rules, hotkey labels, heatmap, waveform, i18n (`ko`/`en`); 9/9 tests pass |
| Wave 2 | `crates/yap-core` | `done` | Config, Keychain, SQLite, Audio (`cpal`), STT (Apple Speech + Whisper + BYOK), LLM (Ollama/Local + BYOK), AppDetector, Intent, Output, Hotkeys, Pipeline; 7/7 tests pass |
| Wave 3 | `crates/yap-app` | `done` | GPUI + `gpui-kit 0.12.0` Main Window (Home, Models, History, Personalization, Dictionary, Settings), Floating Capsule, Floating Ask Panel, macOS Tray |
| Wave 4 | Final Verification & Handoff | `done` | Zero-cloud grep clean, `fmt --check`, `clippy --workspace -D warnings`, `test --workspace`, `build --workspace` |

## Out of Scope (Removed Cloud/Tauri)
- `cloud_request.rs`, `stt/cloud.rs`, `llm/cloud.rs`, `SessionTokenStore`
- `history_sync_*`, `AccountPage`, `UpgradePage`, `better-auth`, `backup.rs`, `share.rs`
- `secure_update.rs`, `update_archive.rs`, `update_install_request.rs`, `deep-link`
- All `tauri` and `tauri-plugin-*` crates

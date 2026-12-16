# Architecture Decision Records

## ADR-001: Workspace & Reference Layout
Status: accepted (2026-12-01)
Context: Porting `../opentypeless` to a pure Rust + GPUI desktop app without modifying the original repository.
Decision: Create a standalone Cargo workspace at `/Users/suapapa/ws/yap` with members `crates/yap-scenes`, `crates/yap-core`, and `crates/yap-app`. Temporary `rust-anything` napi-rs verification crates live under `rust/units/` outside `[workspace].members`.
Consequences: `../opentypeless` remains untouched as ground-truth reference; `rust/units/*` can build independently via `rust-anything build`.

## ADR-002: Removal of OpenTypeless Cloud & Tauri
Status: accepted (2026-12-01)
Context: The user is porting OpenTypeless for local model usage and wants all OpenTypeless-hosted service integrations removed.
Decision: Exclude `cloud_request.rs`, `stt/cloud.rs`, `llm/cloud.rs`, `SessionTokenStore`, `history_sync_*`, cloud backup/restore, share links, `better-auth`, `AccountPage`, `UpgradePage`, `secure_update`/`update_archive`/updater, deep-link, and all `tauri` / `tauri-plugin-*` crates.
Consequences: Zero external calls to `opentypeless.com`; no Tauri runtime or WebView.

## ADR-003: Local-First + BYOK STT/LLM Matrix
Status: accepted (2026-12-01)
Context: Q2=2 selected local-first defaults with BYOK external APIs retained.
Decision:
- STT defaults to `apple-speech` on macOS and `custom-whisper` (`http://localhost:8000/v1`, keyless) for whisper.cpp / faster-whisper / speaches / mlx-audio, while keeping BYOK presets (`openai-whisper`, `groq-whisper`, `glm-asr`, `siliconflow`, `deepgram`, `assemblyai`, `aliyun-qwen3-asr`, `volcengine-doubao`).
- LLM defaults to `ollama` (`http://localhost:11434/v1`, keyless) and `local-openai` (LM Studio / llama-server / mlx_lm.server / vLLM, keyless on localhost), while keeping BYOK presets (`openai`, `gemini`, `claude`, `groq`, `deepseek`, `zhipu`, `moonshot`, `qwen`, `doubao`, `siliconflow`, `openrouter`).
Consequences: Works out of the box with local models and zero API keys, while supporting any BYOK provider via Keychain.

## ADR-004: macOS-First Native Platform Layer
Status: accepted (2026-12-01)
Context: Q3=1 targets macOS (Apple Silicon) as the primary runtime platform.
Decision: Implement macOS native `CGEventTap` (`Fn`, `Fn+Space`, `Fn+LeftShift`), `global-hotkey`, `cpal` audio capture, `enigo` + `CGEvent` Unicode typing + `arboard` clipboard output, macOS frontmost `app_detector`, `Apple Speech` (`SFSpeechRecognizer`), `keyring` (`apple-native`), and `tray-icon` menu bar. Degrade gracefully when Accessibility or Input Monitoring permissions are absent.
Consequences: Clean, panic-free operation on macOS without Linux `xdo` or Windows-only dependencies.

## ADR-005: GPUI + gpui-kit 1.0.0 UI Architecture
Status: accepted (2026-12-01)
Context: User requested GPUI and `https://github.com/longbridge/gpui-kit`.
Decision: Use `gpui-kit = "1.0.0"` (`gpui`, `gpui-base`, `gpui-component`, `gpui-kit-assets`) for the main workspace window, floating Capsule (`WindowKind::PopUp`), and floating Ask panel (`WindowKind::PopUp`). `yap-core` owns a dedicated Tokio runtime and sends `CoreEvent`s to GPUI over `async_channel`.
Consequences: Single-process native GPU UI with no executor conflicts between Tokio and GPUI.

## ADR-006: rust-anything Verification Scope
Status: accepted (2026-12-01)
Context: `src-tauri` is already Rust; `src/` is React/TS where 21 units are UI (`keep` -> replaced by GPUI) and `src/lib/scenes/` + pure helpers are TS logic.
Decision: Use `rust-anything` (`bridge` -> `record` -> `diff` -> `gate`) on `src/lib/scenes/` to verify exact behavioral equivalence before lifting into `crates/yap-scenes`, and maintain `rust/MAP.md`, `rust/DECISIONS.md`, `rust/GLOSSARY.md`, `rust/RULES.md`, and `rust/HANDOFF.md`.
Consequences: Verified TS-to-Rust parity for scene import/export logic, plus clean pure-Rust workspace.

## ADR-007: Local Storage & Keychain Layout
Status: accepted (2026-12-01)
Context: App state must persist locally without Tauri's store plugin.
Decision: Store `config.json` and SQLite `yap.db` under `directories::ProjectDirs::from("dev", "homin", "yap")` (atomic config write), and store optional BYOK API keys in macOS Keychain under service `"dev.homin.yap"`. On startup, best-effort migrate once from legacy `io.yap.yap` app-data and Keychain service `io.yap.desktop` when the new locations are empty. Store optional retry audio as 16kHz mono PCM16 WAV in SQLite (`history_audio`) to avoid C `opusic-c` build complexity.
Consequences: Self-contained local persistence with zero C audio codec build issues.

## ADR-008: Continuous Wave Execution & Verification Bar
Status: accepted (2026-12-01)
Context: Q5=2 requested continuous execution across Waves 0-4.
Decision: Execute all waves continuously and verify completion with: zero cloud/Tauri references in `crates/`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `rust-anything gate` on `scenes-rs`, and `cargo build --workspace`.
Consequences: Clean, verified final deliverable.

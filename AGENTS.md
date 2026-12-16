# AGENTS.md

Guidance for coding agents working in **Yap** — a pure Rust, macOS-first, local-first + BYOK voice-to-text desktop app built with GPUI (`gpui-kit 1.0.0`).

> Keep this file concise. Detailed subsystem guides live in [`docs/`](docs/). Read only the doc(s) relevant to your task.

## Core Product Invariants

1. **Zero Cloud / Zero Tauri**: Never add OpenTypeless SaaS/cloud services (`opentypeless.com`, `better-auth`, `CloudSttProvider`, `CloudLlmProvider`, `history_sync`, `SessionTokenStore`) or `tauri` / `tauri-plugin-*` crates anywhere in `crates/`.
2. **Local-First & Keyless**: `apple-speech`, `custom-whisper`, `ollama`, `local-openai`, and any `localhost` / `127.0.0.1` / `::1` endpoint must work with an empty API key.
3. **macOS-First Graceful Degradation**: Never panic when Accessibility, Microphone, Speech Recognition, or Input Monitoring permissions are missing. Fall back to clipboard output and surface non-fatal status/alerts instead.
4. **Read-Only Reference**: If `../opentypeless` exists as a sibling directory, treat it as read-only reference; never modify it.

## Workspace Layout

```text
yap/
├── Cargo.toml                  # Workspace root (edition 2021; excludes rust/units/scenes-rs)
├── Makefile                    # Dev, test, lint, macOS .app/.dmg/.zip build, sign & notarize
├── packaging/macos/            # Info.plist.in, Entitlements.plist, AppIcon.icns, app-icon.svg
├── crates/
│   ├── yap-scenes/             # Pure logic: built-in/custom scenes, shortcut rules, keycap labels, heatmap, waveform, ko/en i18n
│   ├── yap-core/               # Engine: Tokio runtime, config, SQLite, Keychain, cpal audio, STT/LLM, CGEventTap, CGEvent output
│   └── yap-app/                # Binary `yap`: GPUI + gpui-kit 1.0.0 Main Window, Floating Capsule, Ask Panel, macOS Tray
├── .github/workflows/release.yml # Tag `v*` → signed DMG release + homebrew-tools cask bump
├── scripts/update-homebrew-cask.sh
├── docs/                       # Subsystem guides for agents & developers (see index below)
└── rust/                       # Historical OpenTypeless->Yap port records (ADRs, glossary, research, scenes-rs verification unit)
```

Dependency direction is strictly acyclic: `yap-scenes` ← `yap-core` ← `yap-app`.

## Common Commands

Requires Rust `>= 1.88` (uses `slice::as_chunks`; verified on `rustc 1.100.0`) on macOS 13+.

```sh
make dev        # Run debug app: cargo run -p yap-app
make check      # Format check + clippy (-D warnings): cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
make test       # Run all unit tests: cargo test --workspace
make build      # Release binary: cargo build --release -p yap-app
make app        # Assemble and codesign dist/Yap.app
make package    # Build, sign dist/Yap.app, and create dist/Yap-<version>-<arch>.dmg
make clean      # Remove dist/
```

Run `make check && make test` before finishing any code change.

## Coding Standards & Guardrails

- **Clippy & Formatting**: Run `cargo fmt --all` and keep `cargo clippy --workspace --all-targets -- -D warnings` clean. Prefer `#[expect(clippy::..., reason = "...")]` over `#[allow(...)]`.
- **Error Handling**: Return `Result<_, AppError>` (in `yap-core`) or `anyhow::Result` (in `yap-app`). Never use `.unwrap()` or `.expect()` in fallible production paths.
- **Unicode / UTF-8 Safety**: Korean (`ko` is default UI language), CJK, and emoji are first-class. Never slice arbitrary strings by byte index; use `.chars().take(n)` and preserve UTF-16 surrogate pairs when chunking for macOS `CGEvent`.
- **Threading & Executor Boundaries**:
  - `YapEngine` owns its own 4-worker Tokio runtime and communicates with GPUI via `async_channel::Sender<CoreEvent>` / `Receiver<CoreEvent>`. Never run a Tokio runtime on the GPUI main thread.
  - `tray-icon::TrayIcon` and `global_hotkey::GlobalHotKeyManager` must stay on the GPUI main thread and live for the entire app lifetime.
  - On macOS, **do not** use `enigo` or HIToolbox APIs on background threads (they trigger main-thread assertions). `yap-core` intentionally scopes `enigo` to `cfg(not(target_os = "macos"))` and uses direct `CoreGraphics` `CGEvent` FFI on macOS.
- **Persistence & Secrets**:
  - Write `config.json` atomically (`save_config` writes `.json.tmp` then renames).
  - Never write BYOK API keys to `config.json` or SQLite; store them only in `CredentialStore` (macOS Keychain service `"dev.homin.yap"`). On first launch, migrate once from legacy app-data `io.yap.yap` and Keychain service `io.yap.desktop` when the new locations are empty.
- **UI Responsiveness**: Existing sync helpers on `YapEngine` (`test_stt`, `test_llm`, `preview_scene`, `retry_history_entry`) use `runtime.block_on`. For new slow/network UI actions, prefer spawning asynchronously instead of blocking GPUI click handlers.
- **Testing**: Add unit tests next to the module you touch (`#[cfg(test)] mod tests`). Use `Database::open_in_memory()` for SQLite tests; keep tests deterministic and network-free.

## Documentation Index (`docs/`)

Read the relevant guide before making non-trivial edits in that area:

| Document | Read when working on… |
| --- | --- |
| [`docs/architecture.md`](docs/architecture.md) | Crate boundaries, threading/runtime model, `CoreEvent` flow, voice pipeline state machine, config & SQLite schema |
| [`docs/providers.md`](docs/providers.md) | Adding/modifying STT or LLM providers, keyless/localhost rules, prompt assembly, scenes, dictionary, or voice intents |
| [`docs/ui-gpui.md`](docs/ui-gpui.md) | `gpui-kit 1.0.0` views, `AppState`, themes, i18n, transparent Capsule vs `Root`-wrapped windows, Tray & global hotkeys |
| [`docs/macos-platform.md`](docs/macos-platform.md) | `CGEventTap` (`Fn` hotkeys), `CGEvent` typing/paste, selected-text capture, Apple Speech `objc2`/`block2` FFI, `NSWorkspace`, permissions |
| [`docs/build-and-packaging.md`](docs/build-and-packaging.md) | `Makefile` targets, codesigning, DMG/ZIP packaging, notarization, entitlements, and local STT/LLM server setup for QA |

Historical migration context (OpenTypeless → Yap ADRs, term glossary, and `rust-anything` port notes) is archived under [`rust/`](rust/) (`DECISIONS.md`, `GLOSSARY.md`, `MAP.md`, `RULES.md`).

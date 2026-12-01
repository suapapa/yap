# Yap Handoff & Usage Guide

## Architecture
- **`crates/yap-scenes`**: Pure Rust domain logic (lifted from `rust/units/scenes-rs` gated by `rust-anything`): built-in & custom scene import/export, shortcut validation rules, keycap label formatting, 20-week activity heatmap, audio waveform scaling, and `ko`/`en` i18n.
- **`crates/yap-core`**: Tauri-free, cloud-free voice-to-text engine:
  - Local-first defaults: `apple-speech` (macOS `SFSpeechRecognizer`) or `custom-whisper` (`http://localhost:8000/v1`, keyless) for STT; `ollama` (`http://localhost:11434/v1`, keyless) or `local-openai` (LM Studio / llama-server / MLX) for LLM.
  - BYOK presets kept: OpenAI Whisper, Groq Whisper, Deepgram, AssemblyAI, GLM-ASR, SiliconFlow (STT); OpenAI, Gemini, Claude, Groq, DeepSeek, Zhipu, Moonshot, Qwen, Doubao, SiliconFlow, OpenRouter (LLM) with optional keys stored in macOS Keychain (`io.yap.desktop`).
  - Local persistence under `directories::ProjectDirs::from("io", "yap", "yap")` (`config.json`, `yap.db`).
- **`crates/yap-app`**: Native GPUI desktop app built with `gpui-kit = "0.12.0"` (`gpui-component` 0.12.0) + `tray-icon` + `global-hotkey`:
  - Main workspace window with 6 views: Home, Models, History, Personalization, Dictionary, Settings.
  - Floating Capsule (`WindowKind::PopUp`) with live 16-bar waveform, timer, and cancel button.
  - Floating Ask Panel (`WindowKind::PopUp`) with streaming Markdown rendering (`TextView::markdown`).
  - macOS menu bar tray icon.

## Running
```sh
cargo run -p yap-app
```

## Packaging (macOS)
```sh
make            # Build release binary, sign dist/Yap.app, and package dist/Yap-<version>-<arch>.dmg
make app        # Build and sign dist/Yap.app only
make dmg        # Create and sign DMG
make install    # Install dist/Yap.app into /Applications
make import-cert # Import ~/Documents/인증서.p12 into login.keychain-db for Developer ID signing
make notarize NOTARY_ISSUER=<issuer-uuid> # Notarize & staple using ~/Documents/AuthKey_MD54N3HZD6.p8
```

## Connecting Local Models
- **STT (Local Whisper)**: Start `whisper-server` (`:8080`), `speaches` (`:8000`), or `mlx-audio` (`:8000`), then select **Local / Custom Whisper (Local)** in the **Models -> STT** tab and click **Test Connection**.
- **STT (Apple Speech)**: Built-in on macOS; grant Speech Recognition permission in **Settings -> macOS Permissions**.
- **LLM (Ollama / LM Studio / llama.cpp)**: Start Ollama (`ollama serve`, default `http://localhost:11434/v1`, model `qwen2.5:7b`) or LM Studio (`:1234`), then click **Test Connection** in **Models -> LLM**.

## macOS Permissions
For global `Fn` / `Fn+Space` / `Fn+LeftShift` hotkeys, selected-text capture, and direct typing into other apps, grant **Microphone**, **Accessibility**, **Speech Recognition**, and **Input Monitoring** in System Settings (shortcuts available in **Settings -> macOS Permissions**). If Accessibility is not granted, Yap gracefully falls back to copying results to the clipboard.

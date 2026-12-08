# STT, LLM Providers & Prompt Pipeline

Yap follows a **local-first + BYOK** model: defaults run locally with zero API keys, while external BYOK providers remain supported via macOS Keychain (`CredentialStore`).

---

## Keyless / Local-First Rules (Invariant)

- **STT** (`crates/yap-core/src/stt/config.rs`): `stt_provider_requires_api_key(provider)` returns `false` for `"apple-speech"` and `"custom-whisper"`.
- **LLM** (`crates/yap-core/src/llm/mod.rs`): `provider_requires_api_key(provider, base_url)` returns `false` for `"ollama"`, `"local-openai"`, **or** any URL whose host is `localhost`, `127.0.0.1`, `::1`, or `[::1]` (`is_localhost_url`).
- Never gate local providers on non-empty credentials, and never add any OpenTypeless-hosted `"cloud"` preset (guarded by unit test `default_config_is_local_first_without_cloud`).

---

## STT Provider Matrix

Presets are declared in `STT_PRESETS` (`crates/yap-core/src/config.rs`) and instantiated in `stt::create_provider` (`crates/yap-core/src/stt/mod.rs`):

| Preset ID | Local | Key Req. | Implementation | Default Endpoint / Model |
| --- | --- | --- | --- | --- |
| `apple-speech` *(default)* | Yes | No | `stt/apple_speech.rs` (`SFSpeechRecognizer`) | On-device macOS `Speech.framework` |
| `custom-whisper` | Yes | No | `stt/whisper_compat.rs` | `http://localhost:8000/v1` · `Systran/faster-whisper-large-v3` |
| `openai-whisper` | No | Yes | `stt/whisper_compat.rs` | `https://api.openai.com/v1/audio/transcriptions` · `whisper-1` |
| `groq-whisper` | No | Yes | `stt/whisper_compat.rs` | `https://api.groq.com/openai/v1/audio/transcriptions` · `whisper-large-v3-turbo` |
| `deepgram` | No | Yes | `stt/byok.rs` (`DeepgramProvider`) | `https://api.deepgram.com/v1/listen` · `nova-3` |
| `assemblyai` | No | Yes | `stt/byok.rs` (`AssemblyAiProvider`) | `https://api.assemblyai.com/v2/{upload,transcript}` · `universal` |
| `glm-asr` | No | Yes | `stt/whisper_compat.rs` | `https://open.bigmodel.cn/api/paas/v4/audio/transcriptions` · `glm-asr-2512` (`stream=false`) |
| `siliconflow` | No | Yes | `stt/whisper_compat.rs` | `https://api.siliconflow.cn/v1/audio/transcriptions` · `FunAudioLLM/SenseVoiceSmall` |

Notes:
- `normalize_custom_whisper_endpoint` enforces `http://` or `https://`, rejects embedded URL credentials, and appends `/audio/transcriptions` if absent.
- `WhisperCompatProvider` uploads a 16 kHz mono PCM16 `audio.wav` multipart form; if `api_key` is non-empty, it attaches `Authorization: Bearer <key>`. When `AppConfig::stt_language` is set (non-empty and not `"auto"`/`"multi"`), `normalize_whisper_language` sends the lowercase ISO-639-1 primary subtag in the `language` form field; Auto Detect omits `language`.
- `STT_LANGUAGE_PRESETS` (`crates/yap-core/src/stt/config.rs`) defines the curated ISO-639-1 input languages shared by Whisper (local & remote) and other STT providers; `AppleSpeechProvider` maps two-letter codes (e.g. `ko` → `ko-KR`, `zh` → `zh-CN`) via `apple_locale_for_language`.
- `test_stt_connection` checks `SFSpeechRecognizer` availability for `apple-speech`, probes `/models` (accepting 2xx or 404 as reachable) for `custom-whisper`, and validates API key presence for BYOK presets.
- Every entry in `STT_PRESETS` must be instantiable by `stt::create_provider` (verified by `every_stt_preset_creates_provider`).

### Adding a New STT Provider
1. Add a `SttProviderPreset` entry to `STT_PRESETS` in `crates/yap-core/src/config.rs`.
2. If OpenAI Whisper-compatible: add a branch in `build_known_whisper_config` (`crates/yap-core/src/stt/config.rs`). Otherwise implement `SttProvider` in `crates/yap-core/src/stt/` and wire it in `stt::create_provider` (`crates/yap-core/src/stt/mod.rs`).
3. If local/keyless, update `stt_provider_requires_api_key` in `crates/yap-core/src/stt/config.rs`.
4. Verify `cargo test -p yap-core`.

---

## LLM Provider Matrix

Presets are declared in `LLM_PRESETS` (`crates/yap-core/src/config.rs`) and handled by `OpenAiCompatProvider` (`crates/yap-core/src/llm/openai.rs`):

| Preset ID | Local | Key Req. | Default Base URL | Default Model |
| --- | --- | --- | --- | --- |
| `ollama` *(default)* | Yes | No | `http://localhost:11434/v1` | `qwen2.5:7b` |
| `local-openai` | Yes | No | `http://localhost:1234/v1` | `local-model` |
| `openai` | No | Yes | `https://api.openai.com/v1` | `gpt-4o-mini` |
| `gemini` | No | Yes | `https://generativelanguage.googleapis.com/v1beta/openai` | `gemini-2.5-flash` |
| `claude` | No | Yes | `https://api.anthropic.com/v1` | `claude-3-5-haiku-latest` |
| `groq` | No | Yes | `https://api.groq.com/openai/v1` | `llama-3.3-70b-versatile` |
| `deepseek` | No | Yes | `https://api.deepseek.com/v1` | `deepseek-chat` |
| `zhipu` | No | Yes | `https://open.bigmodel.cn/api/paas/v4` | `glm-4.7` |
| `moonshot` | No | Yes | `https://api.moonshot.cn/v1` | `moonshot-v1-8k` |
| `qwen` | No | Yes | `https://dashscope.aliyuncs.com/compatible-mode/v1` | `qwen-plus` |
| `doubao` | No | Yes | `https://ark.cn-beijing.volces.com/api/v3` | `doubao-pro-32k` |
| `siliconflow` | No | Yes | `https://api.siliconflow.cn/v1` | `Qwen/Qwen2.5-7B-Instruct` |
| `openrouter` | No | Yes | `https://openrouter.ai/api/v1` | `openai/gpt-4o-mini` |

Protocol behavior in `crates/yap-core/src/llm/openai.rs`:
- **OpenAI-compatible** (all except Claude): POST `<base_url>/chat/completions` (unless `base_url` already ends with `/chat/completions`). `polish()` sends `stream: false`; `ask_stream()` sends `stream: true` and parses SSE `data:` frames (`choices[0].delta.content`).
- **Anthropic Claude** (`provider == "claude"` or `base_url` contains `api.anthropic.com`): POST `<base_url>/messages` with `x-api-key` and `anthropic-version: 2023-06-01`. `ask_stream()` currently performs a non-streaming request and forwards the full text in one `on_chunk` callback.
- **Client identification**: All LLM requests send `User-Agent: Yap/<version>` (`LLM_USER_AGENT`), and OpenRouter requests additionally send `X-Title: Yap/<version>`.

### Adding a New LLM Provider
1. Add an `LlmProviderPreset` to `LLM_PRESETS` in `crates/yap-core/src/config.rs`.
2. If it uses a non-OpenAI wire format, add a branch in `crates/yap-core/src/llm/openai.rs` (following the `is_anthropic` pattern) or introduce a dedicated `LlmProvider` impl routed from `llm::create_provider`.
3. If local/keyless, update `provider_requires_api_key` in `crates/yap-core/src/llm/mod.rs`.

---

## Text & Prompt Assembly Pipeline

After STT returns `raw_text`, text flows through these deterministic stages before hitting the LLM:

1. **Correction Rules** (`crates/yap-core/src/dictionary_io.rs`): `apply_correction_rules(&raw_text, &rules)` performs literal substring replacements for all enabled rules in DB order (`id DESC`).
2. **Voice Intent Resolution** (`crates/yap-core/src/voice_intent.rs`): `VoiceIntent::resolve(mode, has_selection, translate_enabled, target_lang)` maps `(VoiceMode, has_selection, translate_enabled)` to one of:
   - `DictateInsert`
   - `EditSelection` (Dictation mode + selected text captured)
   - `TranslateInsert`
   - `TranslateSelection` (Translate mode or `translate_enabled` + selected text)
   - `Ask`
3. **Scene Resolution Priority** (`crates/yap-core/src/personalization.rs`, `resolve_scene_prompt`):
   1. Per-app `AppMapping::custom_scene_id` (from SQLite `app_mappings` matching frontmost app `context.id`).
   2. `family_assignments` matching `context.family` (when `context_adaptation_enabled` is `true`).
   3. Default `SYSTEM_SCENES` preset for that family (`system_{family}`, when adaptation is on and family ≠ `General`).
   4. Global `personalization.active_scene_id`.
   5. Lookup searches `custom_scenes`, then `SYSTEM_SCENES`, then `BUILTIN_SCENES`, falling back to `BUILTIN_SCENES[0]` (`builtin_clean_dictation`).
4. **Polish Prompt Construction** (`crates/yap-core/src/llm/prompt.rs`, `build_polish_prompts`):
   - System prompt combines: base writing-assistant directive, `style_instruction(polish_style, custom_prompt)`, resolved scene prompt, optional `personal_style_prompt`, up to 120 custom `dictionary` words, either a translation target directive (when `is_translation()`) or an explicit “preserve the user's language” rule, and matching `language_variants` entries. App family still selects the scene; the frontmost app label is not injected into the prompt.
   - User prompt wraps `selected_text` + spoken instruction for `EditSelection` / `TranslateSelection`, or passes `raw_text` directly otherwise.
5. **Ask Prompt Construction** (`build_ask_prompts`): Concise Markdown Q&A system prompt, “answer in the user's language” rule, optional `personal_style_prompt`; user prompt includes `selected_text` context if present.

### Custom Scene & Dictionary Import/Export
- **Scenes** (`crates/yap-scenes/src/scenes.rs`): Supports version-1 pack (`{"version": 1, "scenes": [...]}`) or raw JSON array, accepting both camelCase (`promptTemplate`, `createdAt`, `updatedAt`) and snake_case keys. Conflicting IDs are renamed via caller-provided `create_id`.
- **Dictionary** (`crates/yap-core/src/dictionary_io.rs`): Exports version-1 JSON with `words` + `correction_rules`; imports JSON object, JSON string array, or newline/CSV plain text (first column, skipping `"word"` header).

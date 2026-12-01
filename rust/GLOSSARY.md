# Domain Glossary (OpenTypeless -> Yap Rust)

| Original Term | Meaning | Rust Name (`crate::module::Type`) |
| --- | --- | --- |
| `BuiltInScene` | Predefined writing/rewrite prompt template | `yap_scenes::scenes::BuiltInScene` |
| `CustomScene` | User-created or imported scene prompt template | `yap_scenes::scenes::CustomScene` |
| `PolishStyle` | Global rewriting intensity (`off`, `minimal`, `clean`, `structured`, `professional`, `custom`) | `yap_core::config::PolishStyle` |
| `ContextFamily` | App category (`email`, `work_chat`, `personal_chat`, `document`, `project_management`, `developer_collab`, `code_prompt`, `support`, `social`, `general`) | `yap_core::app_detector::ContextFamily` |
| `ContextProfile` | Detected frontmost app metadata + resolved family | `yap_core::app_detector::ContextProfile` |
| `VoiceMode` | Triggered workflow (`Dictation`, `Ask`, `Translate`) | `yap_core::pipeline::VoiceMode` |
| `VoiceIntent` | Parsed spoken intent (dictate, edit selection, translate, ask) | `yap_core::voice_intent::VoiceIntent` |
| `PipelineState` | Current voice pipeline phase (`Idle`, `Preparing`, `Recording`, `Transcribing`, `Polishing`, `Outputting`) | `yap_core::pipeline::PipelineState` |
| `CorrectionRule` | Exact/pattern text replacement rule applied post-STT | `yap_core::storage::CorrectionRule` |
| `HistoryEntry` | Recorded dictation/ask/translate item in SQLite | `yap_core::storage::HistoryEntry` |
| `HotkeyRole` | Role bound to a shortcut (`Dictation`, `Ask`, `Translate`) | `yap_core::hotkey::HotkeyRole` |
| `ShortcutBinding` | Modifiers + primary key + optional native trigger | `yap_scenes::shortcut_rules::ShortcutBinding` |
| `OutputMode` | Text delivery strategy (`AutoKeyboard`, `ClipboardPaste`, `CopyOnly`) | `yap_core::config::OutputMode` |
| `CapsuleState` | Floating recording pill UI state | `yap_app::views::capsule::CapsuleView` |
| `AskSession` | One-shot Q&A question + streaming markdown answer | `yap_app::state::AskSession` |

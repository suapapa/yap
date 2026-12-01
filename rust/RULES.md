# Port Rules

1. Never modify files in `../opentypeless`; it is read-only reference.
2. Never include `opentypeless.com`, `better-auth`, `CloudSttProvider`, `CloudLlmProvider`, `history_sync`, `SessionTokenStore`, or `tauri` in `crates/`.
3. Localhost (`http://localhost`, `http://127.0.0.1`), `ollama`, `local-openai`, `custom-whisper`, and `apple-speech` must work without requiring an API key.
4. Use `#[expect(clippy::..., reason = "...")]` instead of `#[allow(...)]`, and keep `cargo clippy --workspace --all-targets -- -D warnings` clean.
5. Never use `unwrap()` or `expect()` in fallible production paths; return `Result` and degrade gracefully on missing macOS permissions.
6. Handle UTF-8 vs UTF-16 string slicing carefully when porting TS logic (`chars().take(n)` instead of byte slicing).

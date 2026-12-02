# Build, Test & macOS Packaging

All build, verification, bundling, signing, and notarization workflows are driven by the root [`Makefile`](../Makefile).

---

## Development & Verification Commands

```sh
make dev          # Run debug build: cargo run -p yap-app
make check        # cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
make test         # cargo test --workspace (yap-scenes + yap-core + yap-app)
make build        # Release binary: target/release/yap
```

Useful single-crate commands:
```sh
cargo test -p yap-scenes
cargo test -p yap-core
RUST_LOG=debug cargo run -p yap-app
target/release/yap --version
```

Zero-cloud / zero-Tauri sanity grep (should produce no matches in Rust source or `Cargo.toml` files):
```sh
grep -REin --include='*.rs' --include='Cargo.toml' 'opentypeless\.com|better-auth|CloudSttProvider|CloudLlmProvider|history_sync|SessionTokenStore|tauri' crates/
```

---

## macOS Packaging & Distribution

Bundle identifiers and version come from `Makefile` and root `Cargo.toml` (`APP_NAME=Yap`, `BIN_NAME=yap`, `BUNDLE_ID=io.yap.desktop`, `VERSION=0.1.0`):

```sh
make app          # Build release binary, assemble dist/Yap.app, lint Info.plist, codesign & verify
make dmg          # Create dist/Yap-<version>-<arch>.dmg (UDZO + /Applications symlink) and sign
make zip          # Create dist/Yap-<version>-<arch>.zip via ditto
make package      # Default target (`make`): app + dmg
make install      # Copy dist/Yap.app to /Applications (override with INSTALL_DIR=...)
make run          # Build/sign dist/Yap.app and launch via `open`
make clean        # Remove dist/
make clean-all    # Remove dist/ and Cargo target/
```

### Codesigning Identity Resolution
`Makefile` resolves `SIGN_IDENTITY` automatically unless overridden (`make app SIGN_IDENTITY="..."`):
1. First `Developer ID Application: ...` certificate in Keychain (uses `--options runtime --timestamp`)
2. Fallback: first `Apple Development: ...` certificate (uses `--options runtime --timestamp`)
3. Fallback: ad-hoc `-` signature (local development only)

Changing between Development and Developer ID (or Team IDs) invalidates existing Accessibility / Input Monitoring grants for `io.yap.desktop`. Reset with `tccutil reset Accessibility|ListenEvent io.yap.desktop` and re-allow in System Settings — see [`macos-platform.md`](macos-platform.md#signing-certificate-changes--stale-tcc).

`make notarize` verifies Developer ID signing with `codesign -dvv` (not `-dv`). On recent macOS, `-dv` no longer prints `Authority=` lines, which previously caused a false "not signed with Developer ID" failure in CI after a successful codesign.

Inspect available identities and local signing files:
```sh
make signing-info
make import-cert   # Imports ~/Documents/apple-cert/DeveloperID.p12 (password from apple-cert/.env) into login.keychain-db
```

### Notarization & Release
Requires a `Developer ID Application` signature on `dist/Yap.app`:
```sh
# Option A: Using App Store Connect .p8 API key
make notarize NOTARY_ISSUER=<issuer-uuid>

# Option B: Using a stored notarytool keychain profile
make notarize NOTARY_PROFILE=<profile-name>

# Full package + notarize + staple + spctl verification
make release NOTARY_ISSUER=<issuer-uuid>
```

Customizable `Makefile` variables: `SIGN_IDENTITY`, `KEYS_DIR`, `CERT_P12`, `CERT_CER`, `NOTARY_KEY`, `NOTARY_KEY_ID`, `NOTARY_ISSUER`, `NOTARY_PROFILE`, `INSTALL_DIR`, `DIST_DIR`.

### GitHub Release & Homebrew tap

Tag push (`v*`) or manual `release` workflow:

1. Build/sign/notarize on `macos-15` (arm64) and `macos-15-intel` (x86_64)
2. Publish DMG/ZIP assets to the GitHub Release with `gh`
3. Update [`suapapa/homebrew-tools`](https://github.com/suapapa/homebrew-tools) `Casks/yap.rb` via `scripts/update-homebrew-cask.sh`

Install (Homebrew 6+ [tap trust](https://docs.brew.sh/Tap-Trust) required for third-party taps):

```sh
brew tap suapapa/tools
brew trust --cask suapapa/tools/yap
brew install --cask yap
```

Or in one step: `brew install --cask suapapa/tools/yap` (fully qualified install trusts that cask only).

Required repo secrets (same set as `suapapa/gox`): `MACOS_SIGN_P12`, `MACOS_SIGN_P12_PASSWORD`, `MACOS_NOTARY_KEY`, `MACOS_NOTARY_KEY_ID`, `MACOS_NOTARY_ISSUER_ID`, `HOMEBREW_TAP_GITHUB_TOKEN`.

`HOMEBREW_TAP_GITHUB_TOKEN` must be a PAT (or fine-grained token) with **contents: write** on `suapapa/homebrew-tools`. The default `GITHUB_TOKEN` cannot push to another repository; the cask script clones/pushes that tap with an authenticated HTTPS URL.

---

## Local Model Servers for Manual QA

Yap works out of the box with local services and zero API keys:

- **Apple Speech (default STT)**: Built into macOS; grant Speech Recognition permission in **Settings → macOS Permissions** and click **Test Connection** in **Models → STT**.
- **Local Whisper (`custom-whisper`)**:
  - `whisper.cpp` (`whisper-server` on `:8080`): `http://localhost:8080/v1`, model `whisper-1`
  - `speaches` on `:8000`: `http://localhost:8000/v1`, model `Systran/faster-whisper-large-v3`
  - `mlx-audio` on `:8000`: `http://localhost:8000/v1`, model `mlx-community/whisper-large-v3-turbo`
- **Ollama (default LLM)**: Run `ollama serve` (`http://localhost:11434/v1`, default model `qwen2.5:7b`) and click **Test Connection** in **Models → LLM**.
- **LM Studio / `llama-server` / `mlx_lm.server` (`local-openai`)**: Default `http://localhost:1234/v1`, model `local-model` (or your served model name).

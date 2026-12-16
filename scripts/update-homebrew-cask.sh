#!/usr/bin/env bash
# Update Casks/yap.rb in suapapa/homebrew-tools for a published GitHub Release.
#
# Usage:
#   ./scripts/update-homebrew-cask.sh <version> <arm64-dmg> [x86_64-dmg]
#
# Requires:
#   - GH_TOKEN or HOMEBREW_TAP_GITHUB_TOKEN with write access to suapapa/homebrew-tools
#     (default GITHUB_TOKEN cannot push to another repository)
set -euo pipefail

if [ "${1:-}" = "" ] || [ "${2:-}" = "" ]; then
  echo "Usage: $0 <version> <arm64-dmg> [x86_64-dmg]" >&2
  exit 1
fi

VERSION="${1#v}"
ARM_DMG="$2"
INTEL_DMG="${3:-}"
TAP_REPO="suapapa/homebrew-tools"

# Prefer an explicit tap token. An empty GH_TOKEN env (common when a missing
# Actions secret expands to "") would otherwise block gh from falling back.
if [ -n "${HOMEBREW_TAP_GITHUB_TOKEN:-}" ]; then
  GH_TOKEN="$HOMEBREW_TAP_GITHUB_TOKEN"
fi
export GH_TOKEN="${GH_TOKEN:-}"

if [ -z "$GH_TOKEN" ]; then
  echo "GH_TOKEN or HOMEBREW_TAP_GITHUB_TOKEN is required to update ${TAP_REPO}" >&2
  exit 1
fi

if [ ! -f "$ARM_DMG" ]; then
  echo "arm64 DMG not found: $ARM_DMG" >&2
  exit 1
fi

ARM_SHA="$(shasum -a 256 "$ARM_DMG" | awk '{print $1}')"
INTEL_SHA=""
if [ -n "$INTEL_DMG" ]; then
  if [ ! -f "$INTEL_DMG" ]; then
    echo "x86_64 DMG not found: $INTEL_DMG" >&2
    exit 1
  fi
  INTEL_SHA="$(shasum -a 256 "$INTEL_DMG" | awk '{print $1}')"
fi

WORKDIR="$(mktemp -d)"
cleanup() { rm -rf "$WORKDIR"; }
trap cleanup EXIT

TAP_DIR="$WORKDIR/homebrew-tools"
# Clone/push with an authenticated HTTPS URL. `gh repo clone` can succeed while
# leaving a credential-less origin, and `git push` then fails in CI with:
#   fatal: could not read Username for 'https://github.com': Device not configured
git clone --depth 1 \
  "https://x-access-token:${GH_TOKEN}@github.com/${TAP_REPO}.git" \
  "$TAP_DIR"
# Keep the stored remote credential-free so the token is not written to .git/config.
git -C "$TAP_DIR" remote set-url origin "https://github.com/${TAP_REPO}.git"
mkdir -p "$TAP_DIR/Casks"

if [ -n "$INTEL_SHA" ]; then
  cat >"$TAP_DIR/Casks/yap.rb" <<EOF
# typed: false
# frozen_string_literal: true

cask "yap" do
  arch arm: "arm64", intel: "x86_64"

  version "${VERSION}"
  sha256 arm:   "${ARM_SHA}",
         intel: "${INTEL_SHA}"

  url "https://github.com/suapapa/yap/releases/download/v#{version}/Yap-#{version}-#{arch}.dmg"
  name "YAP"
  desc "Local-first voice-to-text desktop app for macOS"
  homepage "https://github.com/suapapa/yap"

  depends_on macos: :ventura

  app "Yap.app"

  zap trash: [
    "~/Library/Application Support/dev.homin.yap",
    "~/Library/Caches/dev.homin.yap",
    "~/Library/Logs/dev.homin.yap",
    "~/Library/Preferences/dev.homin.yap.plist",
  ]
end
EOF
else
  cat >"$TAP_DIR/Casks/yap.rb" <<EOF
# typed: false
# frozen_string_literal: true

cask "yap" do
  version "${VERSION}"
  sha256 "${ARM_SHA}"

  url "https://github.com/suapapa/yap/releases/download/v#{version}/Yap-#{version}-arm64.dmg"
  name "YAP"
  desc "Local-first voice-to-text desktop app for macOS"
  homepage "https://github.com/suapapa/yap"

  depends_on macos: :ventura
  depends_on arch: :arm64

  app "Yap.app"

  zap trash: [
    "~/Library/Application Support/dev.homin.yap",
    "~/Library/Caches/dev.homin.yap",
    "~/Library/Logs/dev.homin.yap",
    "~/Library/Preferences/dev.homin.yap.plist",
  ]
end
EOF
fi

git -C "$TAP_DIR" config user.name "github-actions[bot]"
git -C "$TAP_DIR" config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git -C "$TAP_DIR" add Casks/yap.rb

if git -C "$TAP_DIR" diff --cached --quiet; then
  echo "homebrew-tools cask already up to date for yap ${VERSION}"
  exit 0
fi

git -C "$TAP_DIR" commit -m "Brew cask update for yap version v${VERSION}"
# Pass credentials only on the push URL (not via interactive prompt / empty helper).
git -C "$TAP_DIR" push \
  "https://x-access-token:${GH_TOKEN}@github.com/${TAP_REPO}.git" \
  HEAD:main
echo "Updated ${TAP_REPO} Casks/yap.rb to v${VERSION}"

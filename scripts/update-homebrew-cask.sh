#!/usr/bin/env bash
# Update Casks/yap.rb in suapapa/homebrew-tools for a published GitHub Release.
#
# Usage:
#   ./scripts/update-homebrew-cask.sh <version> <arm64-dmg> [x86_64-dmg]
#
# Requires:
#   - gh authenticated with write access to suapapa/homebrew-tools
#   - GH_TOKEN / HOMEBREW_TAP_GITHUB_TOKEN when running in CI
set -euo pipefail

if [ "${1:-}" = "" ] || [ "${2:-}" = "" ]; then
  echo "Usage: $0 <version> <arm64-dmg> [x86_64-dmg]" >&2
  exit 1
fi

VERSION="${1#v}"
ARM_DMG="$2"
INTEL_DMG="${3:-}"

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
gh repo clone suapapa/homebrew-tools "$TAP_DIR" -- --depth 1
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

  depends_on macos: ">= :ventura"

  app "Yap.app"

  zap trash: [
    "~/Library/Application Support/io.yap.yap",
    "~/Library/Caches/io.yap.yap",
    "~/Library/Logs/io.yap.yap",
    "~/Library/Preferences/io.yap.desktop.plist",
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

  depends_on macos: ">= :ventura"
  depends_on arch: :arm64

  app "Yap.app"

  zap trash: [
    "~/Library/Application Support/io.yap.yap",
    "~/Library/Caches/io.yap.yap",
    "~/Library/Logs/io.yap.yap",
    "~/Library/Preferences/io.yap.desktop.plist",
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
git -C "$TAP_DIR" push origin HEAD:main
echo "Updated suapapa/homebrew-tools Casks/yap.rb to v${VERSION}"

#!/bin/bash
set -euo pipefail
[[ $(cat xiao/version) == "$VERSION" ]]
tmp=$RUNNER_TEMP/official
mkdir -p "$tmp" "$RUNNER_TEMP/out"
curl --proto '=https' --proto-redir '=https' -fLsS --retry 3 -o "$tmp/official.zip" "https://github.com/anomalyco/opencode/releases/download/v$VERSION/opencode-desktop-mac-arm64.zip"
echo "$DIGEST  $tmp/official.zip" | shasum -a 256 -c -
ditto -x -k "$tmp/official.zip" "$tmp"
export XIAO_CLI="$tmp/OpenCode.app/Contents/Resources" XIAO_OUT="$RUNNER_TEMP/out" XIAO_CARGO=cargo XIAO_PROFILE=release-quick
if [[ $(uname -m) == x86_64 ]]; then
  # Exercise the same source natively before building the arm64 distribution.
  export OPENCODE_RUNE_VERSION="$VERSION"
  cargo build --locked --profile dev-fast -p opencode-desktop
  demo="$PWD/target/dev-fast/opencode-desktop"
  export CARGO_BUILD_TARGET=aarch64-apple-darwin
  rustup target add "$CARGO_BUILD_TARGET"
fi
bash scripts/xiaoxiong-macos.sh
cd "$XIAO_OUT"
app=OpenCode-Xiao.app
lipo -verify_arch arm64 "$app/Contents/MacOS/OpenCode-Xiao"
codesign --verify --deep --strict "$app"
"${demo:-$app/Contents/MacOS/OpenCode-Xiao}" --demo --plugins-eager --snap preview.png --tree tree.json
grep -q 'model-mascot' tree.json
ditto -c -k --keepParent "$app" OpenCode-Xiao-macos-arm64.zip
hdiutil create -quiet -volname OpenCode-Xiao -srcfolder "$app" -format UDZO OpenCode-Xiao-macos-arm64.dmg

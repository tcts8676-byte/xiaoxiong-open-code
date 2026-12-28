#!/bin/bash
set -euo pipefail
[[ $(uname -m) == arm64 && $(cat xiao/version) == "$VERSION" ]]
tmp=$RUNNER_TEMP/official
mkdir -p "$tmp" "$RUNNER_TEMP/out"
curl --proto '=https' --proto-redir '=https' -fLsS --retry 3 -o "$tmp/official.zip" "https://github.com/anomalyco/opencode/releases/download/v$VERSION/opencode-desktop-mac-arm64.zip"
echo "$DIGEST  $tmp/official.zip" | shasum -a 256 -c -
ditto -x -k "$tmp/official.zip" "$tmp"
export XIAO_CLI="$tmp/OpenCode.app/Contents/Resources" XIAO_OUT="$RUNNER_TEMP/out" XIAO_CARGO=cargo XIAO_PROFILE=release-quick
bash scripts/xiaoxiong-macos.sh
cd "$XIAO_OUT"
app=OpenCode-Xiao.app
"$app/Contents/MacOS/OpenCode-Xiao" --demo --plugins-eager --snap preview.png --tree tree.json
grep -q 'model-mascot' tree.json
ditto -c -k --keepParent "$app" OpenCode-Xiao-macos-arm64.zip
hdiutil create -quiet -volname OpenCode-Xiao -srcfolder "$app" -format UDZO OpenCode-Xiao-macos-arm64.dmg
